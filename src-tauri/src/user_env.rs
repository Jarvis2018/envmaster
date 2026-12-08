use std::collections::BTreeMap;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::agent_variables::{self, VariableStatus};

pub const ENV_FILE: &str = "environment.zsh";
const HEADER: &str = "# EnvMaster environment v1";
const EXPORT: &str = r"\builtin \typeset -gx -- $'";
const INVALID_FILE: &str = "EnvMaster 的变量文件格式异常，无法读取或保存。";

pub fn list() -> Result<Vec<String>, String> {
    Ok(Environment::open(&data_dir()?)?.keys())
}

pub fn get(key: &str) -> Result<String, String> {
    Environment::open(&data_dir()?)?
        .variables
        .remove(key)
        .ok_or_else(|| "找不到该变量。".into())
}

pub fn set(original_key: Option<&str>, key: &str, value: &str) -> Result<Vec<String>, String> {
    let mut environment = Environment::open(&data_dir()?)?;
    environment.set(original_key, key, value)?;
    environment.save()?;
    Ok(environment.keys())
}

pub fn delete(key: &str) -> Result<Vec<String>, String> {
    let mut environment = Environment::open(&data_dir()?)?;
    if environment.variables.remove(key).is_none() {
        return Err("找不到该变量。".into());
    }
    environment.save()?;
    Ok(environment.keys())
}

pub(crate) fn check(names: &[&str]) -> Result<Vec<VariableStatus>, String> {
    let environment = Environment::open(&data_dir()?)?;
    agent_variables::check(&environment.variables, names)
}

pub(crate) fn check_prompt(key: &str) -> Result<(), String> {
    let environment = Environment::open(&data_dir()?)?;
    agent_variables::requested_entry(&environment.variables, key)?;
    Ok(())
}

pub(crate) fn save_requested_value(directory: &Path, key: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("请输入变量值。".into());
    }
    let mut environment = Environment::open(directory)?;
    let original = agent_variables::requested_entry(&environment.variables, key)?;
    environment.set(original, key, value)?;
    environment.save()
}

pub(crate) fn data_dir() -> Result<PathBuf, String> {
    dirs::home_dir()
        .map(|path| path.join(".envmaster"))
        .ok_or_else(|| "无法找到用户目录。".into())
}

struct Environment {
    path: PathBuf,
    variables: BTreeMap<String, String>,
    _lock: File,
}

impl Environment {
    fn open(directory: &Path) -> Result<Self, String> {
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

        let lock_path = directory.join("environment.lock");
        let _ = regular_file(&lock_path)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        let lock = options.open(lock_path).map_err(access_error)?;
        lock.lock().map_err(access_error)?;

        let path = directory.join(ENV_FILE);
        let variables = match regular_file(&path)? {
            Some(metadata) => {
                set_mode(&path, &metadata, 0o600)?;
                parse(&fs::read_to_string(&path).map_err(access_error)?)?
            }
            None => BTreeMap::new(),
        };
        Ok(Self {
            path,
            variables,
            _lock: lock,
        })
    }

    fn keys(&self) -> Vec<String> {
        self.variables.keys().cloned().collect()
    }

    fn set(&mut self, original_key: Option<&str>, key: &str, value: &str) -> Result<(), String> {
        validate_variable(key, value)?;
        if original_key != Some(key) && self.variables.contains_key(key) {
            return Err("这个变量已存在。".into());
        }
        if let Some(original_key) = original_key {
            if self.variables.remove(original_key).is_none() {
                return Err("找不到该变量。".into());
            }
        }
        self.variables.insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        crate::files::write_private(&self.path, format_script(&self.variables).as_bytes())
    }
}

pub fn validate_variable(key: &str, value: &str) -> Result<(), String> {
    if !valid_name(key) {
        return Err("变量名须以字母或下划线开头，且只包含英文字母、数字或下划线。".into());
    }
    if reserved_name(key) {
        return Err("这个变量名由 zsh 或 EnvMaster 用于管理会话。".into());
    }
    if value.contains('\0') {
        return Err("变量值不能包含空字符。".into());
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn reserved_name(name: &str) -> bool {
    matches!(
        name,
        "HOME"
            | "ZDOTDIR"
            | "IFS"
            | "PWD"
            | "OLDPWD"
            | "SHLVL"
            | "PS1"
            | "PS2"
            | "PS3"
            | "PS4"
            | "RPS1"
            | "RPS2"
            | "PROMPT"
            | "PROMPT2"
            | "PROMPT3"
            | "PROMPT4"
            | "RPROMPT"
            | "RPROMPT2"
            | "ENVMASTER_ACTIVE_PROJECT"
            | "ENVMASTER_ACTIVE_GROUP"
    )
}

fn access_error(error: io::Error) -> String {
    format!("无法访问 EnvMaster 的变量数据：{error}")
}

fn regular_file(path: &Path) -> Result<Option<Metadata>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(Some(metadata)),
        Ok(_) => Err("EnvMaster 的变量数据必须是实际的文件。".into()),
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

fn format_script(variables: &BTreeMap<String, String>) -> String {
    let mut output = format!("{HEADER}\n");
    for (key, value) in variables {
        append_export(&mut output, key, value);
    }
    output
}

fn append_export(output: &mut String, key: &str, value: &str) {
    use std::fmt::Write as _;

    // An existing integer or array parameter could interpret the value as shell syntax.
    let kind = format!("${{(t){key}-}}");
    write!(
        output,
        "if [[ {kind} == (''|scalar*) && {kind} != *readonly* ]]; then {EXPORT}{key}="
    )
    .expect("writing to a String cannot fail");
    for character in value.chars() {
        match character {
            '\'' => output.push_str("\\'"),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character => output.push(character),
        }
    }
    output.push_str("'; fi\n");
}

fn parse(script: &str) -> Result<BTreeMap<String, String>, String> {
    let mut variables = BTreeMap::new();
    let mut lines = script.split_terminator('\n');
    if lines.next() != Some(HEADER) {
        return Err(INVALID_FILE.into());
    }
    for line in lines {
        let (key, encoded) = line
            .split_once(EXPORT)
            .and_then(|(_, assignment)| assignment.strip_suffix("'; fi"))
            .and_then(|assignment| assignment.split_once('='))
            .filter(|(key, _)| valid_name(key) && !reserved_name(key))
            .ok_or(INVALID_FILE)?;
        let value = decode_value(encoded).ok_or(INVALID_FILE)?;
        let mut expected = String::new();
        append_export(&mut expected, key, &value);
        if expected.strip_suffix('\n') != Some(line)
            || variables.insert(key.to_owned(), value).is_some()
        {
            return Err(INVALID_FILE.into());
        }
    }
    Ok(variables)
}

fn decode_value(encoded: &str) -> Option<String> {
    let mut output = String::new();
    let mut input = encoded.chars();
    while let Some(character) = input.next() {
        let decoded = match character {
            '\\' => match input.next()? {
                '\'' => '\'',
                '\\' => '\\',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                _ => return None,
            },
            '\'' | '\n' | '\r' | '\t' | '\0' => return None,
            other => other,
        };
        output.push(decoded);
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn agent_input_preserves_values_saved_before_the_window_submits() {
        let directory =
            std::env::temp_dir().join(format!("envmaster-global-{}", uuid::Uuid::new_v4()));
        {
            let mut env = Environment::open(&directory).unwrap();
            env.set(None, "EMPTY_CREDENTIAL", "").unwrap();
            env.set(None, "CONFIGURED_CREDENTIAL", "original").unwrap();
            env.save().unwrap();
        }
        assert!(save_requested_value(&directory, "CONFIGURED_CREDENTIAL", "replacement").is_err());
        save_requested_value(&directory, "EMPTY_CREDENTIAL", "first credential").unwrap();
        save_requested_value(&directory, "NEW_CREDENTIAL", "second credential").unwrap();
        let env = Environment::open(&directory).unwrap();
        assert_eq!(env.variables["CONFIGURED_CREDENTIAL"], "original");
        assert_eq!(env.variables["EMPTY_CREDENTIAL"], "first credential");
        assert_eq!(env.variables["NEW_CREDENTIAL"], "second credential");
        drop(env);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn persists_private_zsh_exports_and_rejects_modified_shell_lines() {
        let directory =
            std::env::temp_dir().join(format!("envmaster-env-{}", uuid::Uuid::new_v4()));
        let path = directory.join(ENV_FILE);
        let value =
            "  leading 'quotes' \\\\ \t\n\r$(print unexpected) \x60print unexpected\x60 !\n你好\n";
        {
            let mut env = Environment::open(&directory).unwrap();
            env.set(None, "ENVMASTER_FIXTURE", value).unwrap();
            env.set(None, "ENVMASTER_EMPTY", "").unwrap();
            env.set(None, "ENVMASTER_INTEGER", "protected").unwrap();
            assert!(env.set(None, "ENVMASTER_EMPTY", value).is_err());
            assert!(env.set(None, "ENVMASTER_ARRAY[1]", value).is_err());
            assert!(env.set(None, "ENVMASTER_NUL", "a\0b").is_err());
            env.save().unwrap();
        }
        #[cfg(unix)]
        {
            assert_eq!(
                fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
                0o700
            );
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let saved = Environment::open(&directory).unwrap();
        assert_eq!(saved.variables["ENVMASTER_FIXTURE"], value);
        let output = Command::new("/bin/zsh")
            .args([
                "-f",
                "-c",
                r#"
                    setopt nounset
                    typeset -i ENVMASTER_INTEGER=7
                    () { builtin source "$1"; } "$1"
                    [[ $ENVMASTER_INTEGER == 7 ]] || exit 1
                    /usr/bin/printenv ENVMASTER_EMPTY
                    /usr/bin/printenv ENVMASTER_FIXTURE
                "#,
                "envmaster-test",
            ])
            .arg(&path)
            .env_remove("ENVMASTER_EMPTY")
            .env_remove("ENVMASTER_FIXTURE")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, format!("\n{value}\n").as_bytes());
        assert!(output.stderr.is_empty());
        drop(saved);

        let contents = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{contents}print invalid\n")).unwrap();
        assert!(matches!(Environment::open(&directory), Err(message) if message == INVALID_FILE));
        assert!(fs::read_to_string(&path)
            .unwrap()
            .ends_with("print invalid\n"));
        fs::remove_dir_all(directory).unwrap();
    }
}
