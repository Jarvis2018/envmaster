use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use super::{access_error, regular_file, Group, Store};
use crate::agent_variables::{self, VariableStatus};

const BINDINGS_FILE: &str = "project-bindings.json";

pub(crate) struct Project {
    directory: PathBuf,
    repository: Option<PathBuf>,
    store: Store,
    bindings: BTreeMap<PathBuf, String>,
}

impl Project {
    pub(crate) fn current() -> Result<Self, String> {
        let directory = std::env::current_dir().map_err(project_path_error)?;
        Self::open(&directory, Store::open()?)
    }

    fn open(directory: &Path, store: Store) -> Result<Self, String> {
        let directory = directory.canonicalize().map_err(project_path_error)?;
        let mut repository = None;
        for ancestor in directory.ancestors() {
            if ancestor
                .join(".git")
                .try_exists()
                .map_err(project_path_error)?
            {
                repository = Some(ancestor.to_owned());
                break;
            }
        }

        let path = store.path.with_file_name(BINDINGS_FILE);
        let bindings = if regular_file(&path)?.is_some() {
            let content = fs::read(&path).map_err(access_error)?;
            serde_json::from_slice(&content)
                .map_err(|_| "Couldn't read EnvMaster's project bindings.")?
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            directory,
            repository,
            store,
            bindings,
        })
    }

    pub(crate) fn bind(&mut self, id: &str) -> Result<Group, String> {
        let group = self.store.find(id)?.group.clone();
        let root = self.repository.as_ref().unwrap_or(&self.directory);
        self.bindings.insert(root.clone(), id.to_owned());
        let bytes = serde_json::to_vec_pretty(&self.bindings)
            .map_err(|_| "Couldn't encode EnvMaster's project bindings.")?;
        crate::files::write_private(&self.store.path.with_file_name(BINDINGS_FILE), &bytes)?;
        Ok(group)
    }

    pub(crate) fn group_id(&self) -> Result<&str, String> {
        let id = if let Some(root) = &self.repository {
            self.bindings.get(root)
        } else {
            self.directory
                .ancestors()
                .find_map(|path| self.bindings.get(path))
        };
        let id = id.ok_or(
            "No EnvMaster group is bound to this project. Use `envmaster agent bind <GROUP_ID>`.",
        )?;
        self.store.find(id).map_err(|_| {
            "The bound group was deleted. Use `envmaster agent bind <GROUP_ID>` to choose a group."
        })?;
        Ok(id)
    }

    pub(crate) fn check(&self, names: &[&str]) -> Result<Vec<VariableStatus>, String> {
        let group = self.store.find(self.group_id()?)?;
        agent_variables::check(&group.variables, names)
    }

    pub(crate) fn group(&self) -> Result<&Group, String> {
        Ok(&self.store.find(self.group_id()?)?.group)
    }

    pub(crate) fn add(&mut self, name: &str, value: &str) -> Result<(), String> {
        let id = self.group_id()?.to_owned();
        self.store.find_mut(&id)?.set(None, name, value)?;
        self.store.save()
    }

    pub(crate) fn prompt_group(&self, name: &str) -> Result<&str, String> {
        let id = self.group_id()?;
        agent_variables::requested_entry(&self.store.find(id)?.variables, name)?;
        Ok(id)
    }
}

pub(crate) fn save_requested_value(
    directory: &Path,
    id: &str,
    name: &str,
    value: &str,
) -> Result<(), String> {
    save_input(&mut Store::open_at(directory)?, id, name, value)
}

fn save_input(store: &mut Store, id: &str, name: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("请输入变量值。".into());
    }
    let group = store.find_mut(id)?;
    let original = agent_variables::requested_entry(&group.variables, name)?;
    group.set(original, name, value)?;
    store.save()
}

fn project_path_error(error: io::Error) -> String {
    format!("Couldn't locate the EnvMaster project directory: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groups::tests::Fixture;
    use crate::groups::GroupData;
    use serde_json::json;

    fn fixture_store(path: &Path) -> Store {
        let mut store = Store::open_at(path).unwrap();
        store.groups.push(GroupData {
            group: Group {
                id: "dev".into(),
                name: "Development".into(),
            },
            variables: BTreeMap::from([
                ("API_KEY".into(), "fixture credential".into()),
                ("DATABASE_URL".into(), String::new()),
            ]),
        });
        store.save().unwrap();
        store
    }

    #[test]
    fn projects_use_local_bindings_and_checks_only_return_metadata() {
        let fixture = Fixture::new();
        let store_path = fixture.0.join("store");
        let checkout = fixture.0.join("checkout");
        let subdir = checkout.join("src");
        fs::create_dir_all(&subdir).unwrap();
        fs::write(checkout.join(".git"), "gitdir: /other/worktrees/checkout").unwrap();
        let mut project = Project::open(&subdir, fixture_store(&store_path)).unwrap();
        assert!(project.group_id().is_err());
        project.bind("dev").unwrap();
        drop(project);

        let project = Project::open(&checkout, Store::open_at(&store_path).unwrap()).unwrap();
        let statuses = project
            .check(&["API_KEY", "DATABASE_URL", "LOG_LEVEL"])
            .unwrap();
        assert_eq!(
            serde_json::to_value(statuses).unwrap(),
            json!([
                { "name": "API_KEY", "status": "configured" },
                { "name": "DATABASE_URL", "status": "empty" },
                { "name": "LOG_LEVEL", "status": "missing" }
            ]),
        );
        assert_eq!(project.check(&[]).unwrap().len(), 2);
        drop(project);

        // A separate unbound checkout has no access through the project commands.
        let nested = subdir.join("nested");
        fs::create_dir_all(nested.join(".git")).unwrap();
        let project = Project::open(&nested, Store::open_at(&store_path).unwrap()).unwrap();
        assert!(project.group_id().is_err());
    }

    #[test]
    fn cli_and_input_window_preserve_values_written_since_the_request() {
        let fixture = Fixture::new();
        let mut project = Project::open(&fixture.0, fixture_store(&fixture.0)).unwrap();
        project.bind("dev").unwrap();
        assert!(project
            .add("DATABASE_URL", "would replace placeholder")
            .is_err());
        assert!(project.prompt_group("API_KEY").is_err());
        assert!(project.prompt_group("DATABASE_URL").is_ok());
        assert!(project.prompt_group("LOG_LEVEL").is_ok());
        project.add("LOG_LEVEL", "debug").unwrap();
        drop(project);

        let mut store = Store::open_at(&fixture.0).unwrap();
        assert!(save_input(&mut store, "dev", "LOG_LEVEL", "would overwrite").is_err());
        assert!(save_input(&mut store, "dev", "DATABASE_URL", "").is_err());
        save_input(&mut store, "dev", "DATABASE_URL", "fixture database").unwrap();
        let group = store.find("dev").unwrap();
        assert_eq!(group.variables["LOG_LEVEL"], "debug");
        assert_eq!(group.variables["DATABASE_URL"], "fixture database");
    }
}
