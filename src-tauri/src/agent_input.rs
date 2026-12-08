use std::ffi::OsString;
use std::path::PathBuf;

use serde::Serialize;
use tauri::utils::config::WindowConfig;

use crate::groups::{self, project};
use crate::user_env;

pub(crate) const COMMAND: &str = "agent-input-window";

#[derive(Clone, Serialize)]
struct Request {
    group: Option<groups::Group>,
    name: String,
    #[serde(skip)]
    directory: PathBuf,
}

#[tauri::command]
fn agent_input_details(request: tauri::State<'_, Request>) -> Request {
    request.inner().clone()
}

#[tauri::command]
fn save_agent_input(request: tauri::State<'_, Request>, value: String) -> Result<(), String> {
    match &request.group {
        Some(group) => {
            project::save_requested_value(&request.directory, group.id(), &request.name, &value)
        }
        None => user_env::save_requested_value(&request.directory, &request.name, &value),
    }
}

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> i32 {
    let args = args.collect::<Vec<_>>();
    let (id, name, directory) = match args.as_slice() {
        [name, directory] => (None, name, directory),
        [id, name, directory] => match id.to_str() {
            Some(id) => (Some(id), name, directory),
            None => return 2,
        },
        _ => return 2,
    };
    let Some(name) = name.to_str() else {
        return 2;
    };
    let directory = PathBuf::from(directory);
    let request = user_env::validate_variable(name, "")
        .and_then(|()| id.map(|id| groups::get_group(&directory, id)).transpose())
        .map(|group| Request {
            group,
            name: name.to_owned(),
            directory,
        });
    let request = match request {
        Ok(request) => request,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };

    let mut context = crate::context();
    context.config_mut().app.windows = vec![WindowConfig {
        label: "agent-input".into(),
        title: "EnvMaster".into(),
        center: true,
        width: 440.0,
        height: 345.0,
        min_width: Some(350.0),
        min_height: Some(300.0),
        ..Default::default()
    }];
    let result = tauri::Builder::default()
        .manage(request)
        .invoke_handler(tauri::generate_handler![
            agent_input_details,
            save_agent_input
        ])
        .run(context);
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Couldn't open EnvMaster: {error}");
            1
        }
    }
}
