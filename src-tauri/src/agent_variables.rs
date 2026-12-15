use std::collections::BTreeMap;

use serde::Serialize;

use crate::user_env::validate_variable;

#[derive(PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Configured,
    Empty,
    Missing,
}

#[derive(Serialize)]
pub(crate) struct VariableStatus {
    name: String,
    status: Status,
}

pub(crate) fn check(
    variables: &BTreeMap<String, String>,
    names: &[&str],
) -> Result<Vec<VariableStatus>, String> {
    if names.is_empty() {
        return Ok(variables
            .iter()
            .map(|(name, value)| VariableStatus {
                name: name.clone(),
                status: status(Some(value)),
            })
            .collect());
    }
    names
        .iter()
        .map(|name| {
            validate_variable(name, "")?;
            Ok(VariableStatus {
                name: (*name).to_owned(),
                status: status(matching_key(variables, name).and_then(|key| variables.get(key))),
            })
        })
        .collect()
}

pub(crate) fn requested_entry<'a>(
    variables: &BTreeMap<String, String>,
    name: &'a str,
) -> Result<Option<&'a str>, String> {
    validate_variable(name, "")?;
    match status(matching_key(variables, name).and_then(|key| variables.get(key))) {
        Status::Configured => Err("这个变量已存在。".into()),
        Status::Empty => Ok(Some(name)),
        Status::Missing => Ok(None),
    }
}

pub(crate) fn matching_key<'a>(
    variables: &'a BTreeMap<String, String>,
    name: &str,
) -> Option<&'a str> {
    if let Some((key, _)) = variables.get_key_value(name) {
        return Some(key);
    }
    #[cfg(windows)]
    return variables
        .keys()
        .find(|key| crate::windows::same_name(key, name))
        .map(String::as_str);
    #[cfg(not(windows))]
    None
}

fn status(value: Option<&String>) -> Status {
    match value {
        None => Status::Missing,
        Some(value) if value.is_empty() => Status::Empty,
        Some(_) => Status::Configured,
    }
}
