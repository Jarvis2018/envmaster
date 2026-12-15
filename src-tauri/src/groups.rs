use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::user_env::validate_variable;

pub(crate) mod project;

const GROUPS_FILE: &str = "groups.json";
const LEGACY_FILE: &str = "data.json";
const GROUP_NOT_FOUND: &str = "找不到该分组。";
const VARIABLE_NOT_FOUND: &str = "找不到该变量。";
const INVALID_GROUPS: &str = "无法读取 EnvMaster 的分组数据。";
const INVALID_LEGACY: &str = "无法迁移旧版分组数据，请检查 EnvMaster 用户目录中的 data.json。";

#[derive(Clone, Deserialize, Serialize)]
pub struct Group {
    id: String,
    name: String,
}

impl Group {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
}

#[derive(Deserialize, Serialize)]
struct GroupData {
    #[serde(flatten)]
    group: Group,
    variables: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct LegacyData {
    projects: Vec<Group>,
    #[serde(default)]
    vars: BTreeMap<String, Vec<LegacyVariable>>,
}

#[derive(Deserialize)]
struct LegacyVariable {
    key: String,
    value: String,
}

pub fn list() -> Result<Vec<Group>, String> {
    Ok(Store::open()?
        .groups
        .into_iter()
        .map(|data| data.group)
        .collect())
}

pub fn create(name: &str) -> Result<Group, String> {
    let name = group_name(name)?.to_owned();
    let mut store = Store::open()?;
    let group = Group {
        id: Uuid::new_v4().to_string(),
        name,
    };
    store.groups.push(GroupData {
        group: group.clone(),
        variables: BTreeMap::new(),
    });
    store.save()?;
    Ok(group)
}

pub fn rename(id: &str, name: &str) -> Result<Group, String> {
    let name = group_name(name)?.to_owned();
    let mut store = Store::open()?;
    let group = &mut store.find_mut(id)?.group;
    group.name = name;
    let group = group.clone();
    store.save()?;
    Ok(group)
}

pub fn delete(id: &str) -> Result<(), String> {
    let mut store = Store::open()?;
    let index = store.index(id)?;
    store.groups.remove(index);
    store.save()
}

pub fn keys(id: &str) -> Result<Vec<String>, String> {
    Ok(Store::open()?.find(id)?.variables.keys().cloned().collect())
}

pub fn get(id: &str, key: &str) -> Result<String, String> {
    let store = Store::open()?;
    let variables = &store.find(id)?.variables;
    crate::agent_variables::matching_key(variables, key)
        .map(|key| variables[key].clone())
        .ok_or_else(|| VARIABLE_NOT_FOUND.to_owned())
}

pub(crate) fn get_group(directory: &Path, id: &str) -> Result<Group, String> {
    Ok(Store::open_at(directory)?.find(id)?.group.clone())
}

pub fn set(
    id: &str,
    original_key: Option<&str>,
    key: &str,
    value: &str,
) -> Result<Vec<String>, String> {
    let mut store = Store::open()?;
    let group = store.find_mut(id)?;
    group.set(original_key, key, value)?;
    let keys = group.variables.keys().cloned().collect();
    store.save()?;
    Ok(keys)
}

pub fn delete_variable(id: &str, key: &str) -> Result<Vec<String>, String> {
    let mut store = Store::open()?;
    let group = store.find_mut(id)?;
    let key = crate::agent_variables::matching_key(&group.variables, key)
        .ok_or(VARIABLE_NOT_FOUND)?
        .to_owned();
    group.variables.remove(&key);
    let keys = group.variables.keys().cloned().collect();
    store.save()?;
    Ok(keys)
}

pub fn values(id: &str) -> Result<BTreeMap<String, String>, String> {
    let store = Store::open()?;
    let group = store.find(id)?;
    group.validate_values()?;
    Ok(group.variables.clone())
}

impl GroupData {
    fn set(&mut self, original_key: Option<&str>, key: &str, value: &str) -> Result<(), String> {
        use crate::agent_variables::matching_key;

        validate_variable(key, value)?;
        let original = original_key.and_then(|name| matching_key(&self.variables, name));
        if original_key.is_some() && original.is_none() {
            return Err(VARIABLE_NOT_FOUND.into());
        }
        if matching_key(&self.variables, key).is_some_and(|existing| Some(existing) != original) {
            return Err("这个变量已存在。".into());
        }
        if let Some(original) = original.map(str::to_owned) {
            self.variables.remove(&original);
        }
        self.variables.insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn validate_values(&self) -> Result<(), String> {
        #[cfg(windows)]
        let mut previous: Vec<&str> = Vec::new();
        for (key, value) in &self.variables {
            validate_variable(key, value)
                .map_err(|error| format!("请编辑分组变量 {key:?} 后重试。{error}"))?;
            #[cfg(windows)]
            {
                if previous.iter().any(|other| crate::windows::same_name(other, key)) {
                    return Err(format!("请编辑分组变量 {key:?} 后重试。Windows 变量名不区分大小写。"));
                }
                previous.push(key);
            }
        }
        Ok(())
    }
}

struct Store {
    path: PathBuf,
    groups: Vec<GroupData>,
    _lock: File,
}

impl Store {
    fn open() -> Result<Self, String> {
        Self::open_at(&data_directory()?)
    }

    fn open_at(directory: &Path) -> Result<Self, String> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        builder.mode(0o700);
        match builder.create(directory) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(access_error(error)),
        }
        let metadata = fs::symlink_metadata(directory).map_err(access_error)?;
        if !metadata.is_dir() {
            return Err("EnvMaster 的数据目录必须是实际的目录。".into());
        }
        set_mode(directory, &metadata, 0o700)?;

        let lock_path = directory.join("groups.lock");
        regular_file(&lock_path)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        let lock = options.open(lock_path).map_err(access_error)?;
        lock.lock().map_err(access_error)?;

        let path = directory.join(GROUPS_FILE);
        let mut store = Self {
            path,
            groups: Vec::new(),
            _lock: lock,
        };
        if let Some(metadata) = regular_file(&store.path)? {
            set_mode(&store.path, &metadata, 0o600)?;
            store.groups = load_groups(&store.path)?;
        } else if let Some(groups) = load_legacy(&directory.join(LEGACY_FILE))? {
            store.groups = groups;
            store.save()?;
        }
        Ok(store)
    }

    fn index(&self, id: &str) -> Result<usize, String> {
        self.groups
            .iter()
            .position(|data| data.group.id == id)
            .ok_or_else(|| GROUP_NOT_FOUND.to_owned())
    }

    fn find(&self, id: &str) -> Result<&GroupData, String> {
        Ok(&self.groups[self.index(id)?])
    }

    fn find_mut(&mut self, id: &str) -> Result<&mut GroupData, String> {
        let index = self.index(id)?;
        Ok(&mut self.groups[index])
    }

    fn save(&self) -> Result<(), String> {
        let content = serde_json::to_vec_pretty(&self.groups).map_err(|_| "无法编码分组数据。")?;
        crate::files::write_private(&self.path, &content)
    }
}

pub(crate) fn data_directory() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or("无法找到用户目录。")?;
    Ok(home.join(".envmaster"))
}

fn group_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("请输入分组名称。".into());
    }
    Ok(name)
}

fn load_groups(path: &Path) -> Result<Vec<GroupData>, String> {
    let content = fs::read(path).map_err(access_error)?;
    let groups: Vec<GroupData> = serde_json::from_slice(&content).map_err(|_| INVALID_GROUPS)?;
    check_ids(groups.iter().map(|data| data.group.id.as_str())).map_err(|()| INVALID_GROUPS)?;
    Ok(groups)
}

fn load_legacy(path: &Path) -> Result<Option<Vec<GroupData>>, String> {
    if regular_file(path)?.is_none() {
        return Ok(None);
    }
    let content = fs::read(path).map_err(access_error)?;
    let mut legacy: LegacyData = serde_json::from_slice(&content).map_err(|_| INVALID_LEGACY)?;
    check_ids(legacy.projects.iter().map(|group| group.id.as_str()))
        .map_err(|()| INVALID_LEGACY)?;
    let mut groups = Vec::with_capacity(legacy.projects.len());
    for group in legacy.projects {
        let mut variables = BTreeMap::new();
        for variable in legacy.vars.remove(&group.id).unwrap_or_default() {
            if variables.insert(variable.key, variable.value).is_some() {
                return Err(INVALID_LEGACY.into());
            }
        }
        groups.push(GroupData { group, variables });
    }
    Ok(Some(groups))
}

fn check_ids<'a>(ids: impl IntoIterator<Item = &'a str>) -> Result<(), ()> {
    let mut unique = HashSet::new();
    if ids
        .into_iter()
        .all(|id| !id.is_empty() && unique.insert(id))
    {
        Ok(())
    } else {
        Err(())
    }
}

fn regular_file(path: &Path) -> Result<Option<Metadata>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(Some(metadata)),
        Ok(_) => Err("EnvMaster 的分组数据必须保存在实际的文件中。".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(access_error(error)),
    }
}

fn set_mode(path: &Path, metadata: &Metadata, mode: u32) -> Result<(), String> {
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o777 != mode {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(access_error)?;
    }
    Ok(())
}

fn access_error(error: io::Error) -> String {
    format!("无法访问 EnvMaster 的分组数据：{error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) struct Fixture(pub(super) PathBuf);

    impl Fixture {
        pub(super) fn new() -> Self {
            let path = std::env::temp_dir().join(format!("envmaster-groups-{}", Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn migrates_legacy_groups_once_and_keeps_variable_names_separate() {
        let fixture = Fixture::new();
        let legacy_path = fixture.0.join(LEGACY_FILE);
        let legacy = br#"{
            "projects": [
                {"id":"a","name":"A","description":"old description"},
                {"id":"b","name":"B"}
            ],
            "vars": {
                "a":[{"key":"TOKEN","value":"one\n'quote'"},{"key":"OLD-NAME","value":"old secret"}],
                "b":[{"key":"TOKEN","value":"two"}]
            }
        }"#;
        fs::write(&legacy_path, legacy).unwrap();
        let mut store = Store::open_at(&fixture.0).unwrap();
        assert_eq!(store.find("a").unwrap().group.name, "A");
        let first = store.find_mut("a").unwrap();
        assert_eq!(first.variables["TOKEN"], "one\n'quote'");
        #[cfg(not(windows))]
        {
            let error = first.validate_values().unwrap_err();
            assert!(error.contains("OLD-NAME"));
            assert!(!error.contains("old secret"));
        }
        first
            .set(Some("OLD-NAME"), "OLD_NAME", "old secret")
            .unwrap();
        assert!(first.validate_values().is_ok());
        assert_eq!(store.find("b").unwrap().variables["TOKEN"], "two");
        store.save().unwrap();
        drop(store);

        let mut store = Store::open_at(&fixture.0).unwrap();
        assert_eq!(store.find("a").unwrap().variables["OLD_NAME"], "old secret");
        assert_eq!(fs::read(&legacy_path).unwrap(), legacy);
        #[cfg(unix)]
        {
            assert_eq!(
                fs::metadata(&fixture.0).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert_eq!(
                fs::metadata(&store.path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        store.groups.clear();
        store.save().unwrap();
        drop(store);
        assert!(Store::open_at(&fixture.0).unwrap().groups.is_empty());
    }

    #[test]
    fn refuses_to_overwrite_unreadable_data() {
        let fixture = Fixture::new();
        let legacy_path = fixture.0.join(LEGACY_FILE);
        let groups_path = fixture.0.join(GROUPS_FILE);
        fs::write(&legacy_path, b"invalid JSON").unwrap();
        assert!(matches!(Store::open_at(&fixture.0), Err(error) if error == INVALID_LEGACY));
        assert!(!groups_path.exists());

        fs::write(&groups_path, b"invalid groups").unwrap();
        assert!(matches!(Store::open_at(&fixture.0), Err(error) if error == INVALID_GROUPS));
        assert_eq!(fs::read(&groups_path).unwrap(), b"invalid groups");
    }
}
