use std::collections::BTreeMap;
use std::ffi::OsStr;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
#[cfg(windows)]
use std::{io, os::windows::process::CommandExt};

pub(crate) const ACTIVE_GROUP: &str = "ENVMASTER_ACTIVE_GROUP";
pub(crate) const SHELL_COMMAND: &str = "group-shell";
pub(crate) const RUN_COMMAND: &str = "group-run";

pub fn command(group_id: &str, for_script: bool) -> Result<String, String> {
    crate::groups::values(group_id)?;
    let application = application_path()?;
    if for_script {
        let command = script_command_line(&application, group_id)?;
        let prefix = format!("{command} -- ");
        let quoted = serde_json::to_string(&prefix).expect("a string can always be serialized");
        Ok(quoted[1..quoted.len() - 1].to_owned())
    } else {
        command_line(&application, SHELL_COMMAND, group_id)
    }
}

pub fn run(group_id: &str) -> Result<ExitStatus, String> {
    if std::env::var_os(ACTIVE_GROUP).is_some() {
        return Err("请先退出当前分组终端，再打开其他分组。".into());
    }

    let values = crate::groups::values(group_id)?;
    group_shell(group_id, &values)
        .status()
        .map_err(|error| format!("无法启动分组终端：{error}"))
}

pub fn run_program(
    group_id: &str,
    program: &OsStr,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<i32, String> {
    if std::env::var_os(ACTIVE_GROUP).is_some_and(|active| active != group_id) {
        return Err("请先退出当前分组终端，再使用其他分组启动命令。".into());
    }
    let values = crate::groups::values(group_id)?;
    #[cfg(windows)]
    let args: Vec<_> = args.into_iter().map(|arg| arg.as_ref().to_owned()).collect();
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.args(&args);
    #[cfg(not(windows))]
    command.args(args);
    command.envs(&values).env(ACTIVE_GROUP, group_id);

    #[cfg(unix)]
    let result = Err(command.exec());
    #[cfg(windows)]
    let result = run_windows_program(command, program, &args, &values, group_id);
    #[cfg(not(any(unix, windows)))]
    let result = command.status().map(|status| status.code().unwrap_or(1));

    result.map_err(|error| format!("无法启动 {:?}：{error}", program))
}

#[cfg(windows)]
fn run_windows_program(
    mut command: Command,
    program: &OsStr,
    args: &[std::ffi::OsString],
    values: &BTreeMap<String, String>,
    group_id: &str,
) -> io::Result<i32> {
    let result = command.status();
    let program_path = Path::new(program);
    if program_path.extension().is_none()
        && matches!(&result, Err(error) if error.kind() == io::ErrorKind::NotFound)
    {
        // Rust looks for .exe by default. npm and its project tools often use .cmd.
        for extension in [".com", ".bat", ".cmd"] {
            let mut candidate = program.to_owned();
            candidate.push(extension);
            // With an explicit path, cmd.exe can start even when the batch file is missing.
            if program_path.file_name() != Some(program) && !Path::new(&candidate).is_file() {
                continue;
            }
            match Command::new(candidate)
                .args(args)
                .envs(values)
                .env(ACTIVE_GROUP, group_id)
                .status()
            {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                status => return status.map(|status| status.code().unwrap_or(1)),
            }
        }
    }
    result.map(|status| status.code().unwrap_or(1))
}

#[cfg(target_os = "macos")]
pub fn open(group_id: &str) -> Result<(), String> {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::process::Stdio;

    crate::groups::values(group_id)?;
    let contents = launcher(&application_path()?, group_id)?;
    let path = std::env::temp_dir().join(format!("EnvMaster-{}.command", uuid::Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&path)
        .map_err(|error| format!("无法创建分组终端启动文件：{error}"))?;
    let written = file.write_all(contents.as_bytes());
    drop(file);
    let started = written.and_then(|_| {
        Command::new("/usr/bin/open")
            .args(["-a", "/System/Applications/Utilities/Terminal.app"])
            .arg(&path)
            .stdin(Stdio::null())
            .status()
    });
    match started {
        Ok(status) if status.success() => Ok(()),
        _ => {
            let _ = fs::remove_file(path);
            Err("无法打开终端。可将分组命令粘贴到终端运行。".into())
        }
    }
}

#[cfg(windows)]
pub fn open(group_id: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE;

    let values = crate::groups::values(group_id)?;
    let environment = crate::windows::user_environment().map_err(terminal_error)?;
    let mut shell = group_shell(group_id, &values);
    shell
        .env_clear()
        .envs(environment)
        .envs(&values)
        .env(ACTIVE_GROUP, group_id);
    if let Some(home) = dirs::home_dir() {
        shell.current_dir(home);
    }
    shell
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(terminal_error)
}

#[cfg(windows)]
fn terminal_error(error: io::Error) -> String {
    format!("无法启动分组终端：{error}")
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn open(_group_id: &str) -> Result<(), String> {
    Err("当前系统无法从 EnvMaster 打开 macOS 终端。".into())
}

fn application_path() -> Result<PathBuf, String> {
    let application =
        std::env::current_exe().map_err(|error| format!("无法定位 EnvMaster：{error}"))?;
    #[cfg(windows)]
    let application = application.with_file_name("envmaster-cli.exe");
    Ok(application)
}

fn command_line(application: &Path, subcommand: &str, group_id: &str) -> Result<String, String> {
    let application = application
        .to_str()
        .ok_or("EnvMaster 的路径无法用于终端命令。")?;
    #[cfg(windows)]
    let prefix = "& ";
    #[cfg(not(windows))]
    let prefix = "";
    Ok(format!(
        "{prefix}{} {subcommand} {}",
        quote(application),
        quote(group_id)
    ))
}

#[cfg(not(windows))]
fn script_command_line(application: &Path, group_id: &str) -> Result<String, String> {
    command_line(application, RUN_COMMAND, group_id)
}

#[cfg(windows)]
fn script_command_line(application: &Path, group_id: &str) -> Result<String, String> {
    let application = application
        .to_str()
        .ok_or("EnvMaster 的路径无法用于终端命令。")?;
    if [application, group_id]
        .iter()
        .any(|value| value.contains(['"', '%', '\r', '\n']) || value.ends_with('\\'))
    {
        return Err("EnvMaster 的路径或分组 ID 无法用于 Windows 脚本命令。".into());
    }
    Ok(format!("\"{application}\" {RUN_COMMAND} \"{group_id}\""))
}

#[cfg(not(windows))]
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(windows)]
fn quote(value: &str) -> String {
    let mut quoted = String::from("'");
    for character in value.chars() {
        if matches!(character, '\'' | '\u{2018}' | '\u{2019}') {
            quoted.push(character);
        }
        quoted.push(character);
    }
    quoted.push('\'');
    quoted
}

#[cfg(target_os = "macos")]
fn launcher(application: &Path, group_id: &str) -> Result<String, String> {
    let command = command_line(application, SHELL_COMMAND, group_id)?;
    let startup = quote(r#"builtin exec "$@""#);
    Ok(format!(
        "#!/bin/sh\n/bin/rm -f -- \"$0\"\ncd \"$HOME\" || exit 1\nexec /bin/zsh -ilc {startup} envmaster {command}\n",
    ))
}

#[cfg(not(windows))]
fn group_shell(group_id: &str, values: &BTreeMap<String, String>) -> Command {
    let mut shell = Command::new("/bin/zsh");
    shell
        .args(["-f", "-i"])
        .envs(values)
        .env(ACTIVE_GROUP, group_id);
    shell
}

#[cfg(windows)]
fn group_shell(group_id: &str, values: &BTreeMap<String, String>) -> Command {
    let program = crate::windows::system_program(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut shell = Command::new(program);
    shell
        .args(["-NoLogo", "-NoProfile"])
        .envs(values)
        .env(ACTIVE_GROUP, group_id);
    shell
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn generates_commands_for_the_target_shell() {
        let executable = Path::new(r"C:\User's Apps\EnvMaster\envmaster-cli.exe");
        assert_eq!(
            command_line(executable, SHELL_COMMAND, "fixture").unwrap(),
            r"& 'C:\User''s Apps\EnvMaster\envmaster-cli.exe' group-shell 'fixture'"
        );
        assert_eq!(
            script_command_line(executable, "fixture").unwrap(),
            r#""C:\User's Apps\EnvMaster\envmaster-cli.exe" group-run "fixture""#
        );
        assert!(script_command_line(executable, "%variable%").is_err());
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn group_shell_keeps_global_values_and_overrides_matching_keys() {
        let values = BTreeMap::from([
            (
                "ENVMASTER_FIXTURE".to_owned(),
                "group with 'quotes'\nand $signs".to_owned(),
            ),
            ("EMPTY_FIXTURE".to_owned(), String::new()),
        ]);
        let output = group_shell("fixture", &values)
            .env("GLOBAL_FIXTURE", "global")
            .args([
                "-c",
                r#"printf '<%s> <%s> <%s> <%s>' "$GLOBAL_FIXTURE" "$ENVMASTER_FIXTURE" "$EMPTY_FIXTURE" "$ENVMASTER_ACTIVE_GROUP""#,
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            output.stdout,
            b"<global> <group with 'quotes'\nand $signs> <> <fixture>"
        );
    }

    #[test]
    fn launcher_removes_itself_and_applies_normal_zsh_startup() {
        let root =
            std::env::temp_dir().join(format!("envmaster-terminal-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let executable = root.join("EnvMaster's app");
        fs::write(
            &executable,
            b"#!/bin/sh\nprintf '%s\\n' \"$ENVMASTER_GLOBAL_FIXTURE\" \"$@\"\n",
        )
        .unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(
            root.join(".zshrc"),
            b"export ENVMASTER_GLOBAL_FIXTURE=fixture\n",
        )
        .unwrap();
        let path = root.join("EnvMaster.command");
        fs::write(&path, launcher(&executable, "fixture's group").unwrap()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();

        let output = Command::new(&path)
            .env_clear()
            .env("HOME", &root)
            .env("ZDOTDIR", &root)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        let removed = !path.exists();
        fs::remove_dir_all(root).unwrap();

        assert!(output.status.success(), "{:?}", output.stderr);
        assert_eq!(output.stdout, b"fixture\ngroup-shell\nfixture's group\n");
        assert!(removed);
    }
}
