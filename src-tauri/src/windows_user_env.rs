use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use winreg::enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ, REG_SZ};
use winreg::types::{FromRegValue, ToRegValue};
use winreg::{RegKey, RegValue};

use crate::agent_variables::{self, VariableStatus};

const NOT_FOUND: &str = "找不到该变量。";
const DUPLICATE: &str = "这个变量已存在。";

pub fn list() -> Result<Vec<String>, String> {
    Ok(variables()?.into_keys().collect())
}

pub fn get(key: &str) -> Result<String, String> {
    validate_variable(key, "")?;
    let registry = registry(KEY_QUERY_VALUE)?.ok_or(NOT_FOUND)?;
    let raw = raw_value(&registry, key)?.ok_or(NOT_FOUND)?;
    string_value(&raw).ok_or_else(|| NOT_FOUND.into())
}

pub fn set(original_key: Option<&str>, key: &str, value: &str) -> Result<Vec<String>, String> {
    let lock = lock()?;
    let registry = writable_registry()?;
    save(&registry, original_key, key, value)?;
    drop(lock);
    crate::windows::notify_environment_changed();
    Ok(read_variables(&registry)?.into_keys().collect())
}

pub fn delete(key: &str) -> Result<Vec<String>, String> {
    validate_variable(key, "")?;
    let lock = lock()?;
    let registry = registry(KEY_QUERY_VALUE | KEY_SET_VALUE)?.ok_or(NOT_FOUND)?;
    raw_value(&registry, key)?
        .and_then(|raw| string_value(&raw))
        .ok_or(NOT_FOUND)?;
    registry.delete_value(key).map_err(access_error)?;
    drop(lock);
    crate::windows::notify_environment_changed();
    Ok(read_variables(&registry)?.into_keys().collect())
}

pub(crate) fn check(names: &[&str]) -> Result<Vec<VariableStatus>, String> {
    agent_variables::check(&variables()?, names)
}

pub(crate) fn check_prompt(key: &str) -> Result<(), String> {
    agent_variables::requested_entry(&variables()?, key)?;
    Ok(())
}

pub(crate) fn save_requested_value(_directory: &Path, key: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("请输入变量值。".into());
    }
    let lock = lock()?;
    let registry = writable_registry()?;
    let variables = read_variables(&registry)?;
    let original = agent_variables::requested_entry(&variables, key)?;
    save(&registry, original, key, value)?;
    drop(lock);
    crate::windows::notify_environment_changed();
    Ok(())
}

pub(crate) fn data_dir() -> Result<PathBuf, String> {
    crate::groups::data_directory()
}

pub fn validate_variable(key: &str, value: &str) -> Result<(), String> {
    if key.trim().is_empty() || key.contains(['=', '\0']) {
        return Err("Windows 变量名不能为空，也不能包含等号或空字符。".into());
    }
    if ["ENVMASTER_ACTIVE_PROJECT", "ENVMASTER_ACTIVE_GROUP"]
        .iter()
        .any(|reserved| crate::windows::same_name(key, reserved))
    {
        return Err("这个变量名由 EnvMaster 用于管理会话。".into());
    }
    if value.contains('\0') {
        return Err("变量值不能包含空字符。".into());
    }
    Ok(())
}

fn registry(access: u32) -> Result<Option<RegKey>, String> {
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Environment", access) {
        Ok(registry) => Ok(Some(registry)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(access_error(error)),
    }
}

fn writable_registry() -> Result<RegKey, String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags("Environment", KEY_QUERY_VALUE | KEY_SET_VALUE)
        .map(|(key, _)| key)
        .map_err(access_error)
}

fn lock() -> Result<File, String> {
    let directory = data_dir()?;
    fs::create_dir_all(&directory).map_err(access_error)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("environment.lock"))
        .map_err(access_error)?;
    lock.lock().map_err(access_error)?;
    Ok(lock)
}

fn variables() -> Result<BTreeMap<String, String>, String> {
    match registry(KEY_QUERY_VALUE)? {
        Some(registry) => read_variables(&registry),
        None => Ok(BTreeMap::new()),
    }
}

fn read_variables(registry: &RegKey) -> Result<BTreeMap<String, String>, String> {
    let mut entries = BTreeMap::new();
    for entry in registry.enum_values() {
        let (name, raw) = entry.map_err(access_error)?;
        if validate_variable(&name, "").is_ok() {
            if let Some(value) = string_value(&raw) {
                entries.insert(name, value);
            }
        }
    }
    Ok(entries)
}

fn raw_value(registry: &RegKey, key: &str) -> Result<Option<RegValue<'static>>, String> {
    match registry.get_raw_value(key) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(access_error(error)),
    }
}

fn string_value(raw: &RegValue<'_>) -> Option<String> {
    if matches!(raw.vtype, REG_SZ | REG_EXPAND_SZ) {
        String::from_reg_value(raw).ok()
    } else {
        None
    }
}

fn save(registry: &RegKey, original: Option<&str>, key: &str, value: &str) -> Result<(), String> {
    validate_variable(key, value)?;
    let previous = original
        .map(|name| {
            validate_variable(name, "")?;
            raw_value(registry, name)?
                .filter(|raw| string_value(raw).is_some())
                .ok_or_else(|| NOT_FOUND.to_owned())
        })
        .transpose()?;
    let renamed = original.filter(|name| !crate::windows::same_name(name, key));
    if (original.is_none() || renamed.is_some()) && raw_value(registry, key)?.is_some() {
        return Err(DUPLICATE.into());
    }

    let mut updated = value.to_reg_value();
    // Keep expansion behavior for existing values such as the user's Path.
    if let Some(previous) = previous {
        updated.vtype = previous.vtype;
    }
    registry.set_raw_value(key, &updated).map_err(access_error)?;
    if let Some(original) = renamed {
        if let Err(error) = registry.delete_value(original) {
            registry.delete_value(key).map_err(access_error)?;
            return Err(access_error(error));
        }
    }
    Ok(())
}

fn access_error(error: io::Error) -> String {
    format!("无法访问 Windows 用户环境变量：{error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_expandable_values_and_prevents_case_insensitive_duplicates() {
        let parent = RegKey::predef(HKEY_CURRENT_USER);
        let path = format!(r"Software\EnvMaster\Tests\{}", uuid::Uuid::new_v4());
        let (registry, _) = parent.create_subkey(&path).unwrap();
        let mut old = r"%USERPROFILE%\bin".to_reg_value();
        old.vtype = REG_EXPAND_SZ;
        registry.set_raw_value("Fixture", &old).unwrap();

        assert!(save(&registry, None, "FIXTURE", "duplicate").is_err());
        let value = r"%LOCALAPPDATA%\示例";
        save(&registry, Some("fixture"), "Renamed", value).unwrap();
        assert!(raw_value(&registry, "Fixture").unwrap().is_none());
        let raw = raw_value(&registry, "RENAMED").unwrap().unwrap();
        assert_eq!(raw.vtype, REG_EXPAND_SZ);
        assert_eq!(string_value(&raw).as_deref(), Some(value));
        drop(registry);
        parent.delete_subkey(path).unwrap();
    }
}
