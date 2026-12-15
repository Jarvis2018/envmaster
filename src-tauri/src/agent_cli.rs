use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::groups::{self, project::Project};
use crate::user_env;

pub(crate) const COMMAND: &str = "agent";
pub(crate) const RUN_COMMAND: &str = "project-run";

const HELP: &str = "Usage:
  envmaster agent groups
  envmaster agent current-group
  envmaster agent create-group <NAME>
  envmaster agent bind <GROUP_ID>
  envmaster agent check [--global] [NAME...]
  envmaster agent set [--global] <NAME> <NON_SECRET_VALUE>
  envmaster agent prompt [--global] <NAME>

Commands use the bound group in your project directory by default.
Use --global for EnvMaster's global variables. No project binding is needed.
For local development, use envmaster project-run -- <PROGRAM> [ARGS...].";

#[derive(Serialize)]
struct Change<'a> {
    name: &'a str,
    status: &'static str,
}

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> i32 {
    let Ok(args) = args
        .map(OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
    else {
        eprintln!("EnvMaster agent commands require UTF-8 arguments.");
        return 2;
    };
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let result = match args.as_slice() {
        [] | ["-h" | "--help" | "help"] => {
            println!("{HELP}");
            return 0;
        }
        ["groups"] => groups::list().and_then(json),
        ["current-group"] => Project::current().and_then(|project| json(project.group()?)),
        ["create-group", name] => groups::create(name).and_then(json),
        ["bind", id] => Project::current().and_then(|mut project| json(project.bind(id)?)),
        ["check", "--global", names @ ..] => user_env::check(names).and_then(json),
        ["check", names @ ..] => Project::current().and_then(|project| json(project.check(names)?)),
        ["set", "--global", name, value] => {
            user_env::set(None, name, value).and_then(|_| report(name, "saved"))
        }
        ["prompt", "--global", name] => user_env::check_prompt(name)
            .and_then(|()| open_input(None, name))
            .and_then(|()| report(name, "input_requested")),
        ["set" | "prompt", "--global", ..] => {
            eprintln!("{HELP}");
            return 2;
        }
        ["set", name, value] => Project::current()
            .and_then(|mut project| project.add(name, value))
            .and_then(|()| report(name, "saved")),
        ["prompt", name] => Project::current().and_then(|project| {
            let id = project.prompt_group(name)?.to_owned();
            drop(project);
            open_input(Some(&id), name)?;
            report(name, "input_requested")
        }),
        _ => {
            eprintln!("{HELP}");
            return 2;
        }
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

pub(crate) fn run_project(
    program: &OsStr,
    args: impl IntoIterator<Item = OsString>,
) -> Result<i32, String> {
    let id = Project::current()?.group_id()?.to_owned();
    crate::group_terminal::run_program(&id, program, args)
}

fn json(value: impl Serialize) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, &value).map_err(output_error)?;
    writeln!(stdout).map_err(output_error)
}

fn output_error(error: impl std::fmt::Display) -> String {
    format!("Couldn't write EnvMaster's response: {error}")
}

fn report(name: &str, status: &'static str) -> Result<(), String> {
    json(Change { name, status })
}

fn open_input(group_id: Option<&str>, name: &str) -> Result<(), String> {
    let directory = if group_id.is_some() {
        groups::data_directory()?
    } else {
        user_env::data_dir()?
    };
    let executable = std::env::current_exe().map_err(open_error)?;
    #[cfg(windows)]
    let executable = executable.with_file_name("envmaster.exe");
    let arguments = std::iter::once(crate::agent_input::COMMAND)
        .chain(group_id)
        .chain(std::iter::once(name));

    #[cfg(target_os = "macos")]
    if let Some(bundle) = executable
        .ancestors()
        .nth(3)
        .filter(|path| path.extension() == Some(OsStr::new("app")))
    {
        let status = Command::new("/usr/bin/open")
            .args(["-n", "-a"])
            .arg(bundle)
            .arg("--args")
            .args(arguments)
            .arg(directory)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .map_err(open_error)?;
        return if status.success() {
            Ok(())
        } else {
            Err("Couldn't open EnvMaster's input window.".into())
        };
    }

    Command::new(executable)
        .args(arguments)
        .arg(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(open_error)
}

fn open_error(error: io::Error) -> String {
    format!("Couldn't open EnvMaster: {error}")
}
