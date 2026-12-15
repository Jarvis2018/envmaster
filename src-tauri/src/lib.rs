mod agent_cli;
mod agent_input;
mod agent_skill;
mod agent_variables;
mod files;
mod group_terminal;
mod groups;
mod updates;
#[cfg_attr(windows, path = "windows_user_env.rs")]
mod user_env;
#[cfg(windows)]
mod windows;
#[cfg(not(windows))]
mod zsh_integration;

#[tauri::command]
fn list_user_env() -> Result<Vec<String>, String> {
    user_env::list()
}

#[tauri::command]
fn get_user_env(key: String) -> Result<String, String> {
    user_env::get(&key)
}

#[tauri::command]
fn set_user_env(
    original_key: Option<String>,
    key: String,
    value: String,
) -> Result<Vec<String>, String> {
    user_env::set(original_key.as_deref(), &key, &value)
}

#[tauri::command]
fn delete_user_env(key: String) -> Result<Vec<String>, String> {
    user_env::delete(&key)
}

#[tauri::command]
#[cfg(not(windows))]
fn zsh_integration_status() -> Result<zsh_integration::IntegrationStatus, String> {
    zsh_integration::status()
}

#[tauri::command]
#[cfg(not(windows))]
fn set_zsh_integration(enabled: bool) -> Result<zsh_integration::IntegrationStatus, String> {
    zsh_integration::configure(enabled)
}

#[tauri::command]
fn list_groups() -> Result<Vec<groups::Group>, String> {
    groups::list()
}

#[tauri::command]
fn create_group(name: String) -> Result<groups::Group, String> {
    groups::create(&name)
}

#[tauri::command]
fn rename_group(group_id: String, name: String) -> Result<groups::Group, String> {
    groups::rename(&group_id, &name)
}

#[tauri::command]
fn delete_group(group_id: String) -> Result<(), String> {
    groups::delete(&group_id)
}

#[tauri::command]
fn list_group_env(group_id: String) -> Result<Vec<String>, String> {
    groups::keys(&group_id)
}

#[tauri::command]
fn get_group_env(group_id: String, key: String) -> Result<String, String> {
    groups::get(&group_id, &key)
}

#[tauri::command]
fn set_group_env(
    group_id: String,
    original_key: Option<String>,
    key: String,
    value: String,
) -> Result<Vec<String>, String> {
    groups::set(&group_id, original_key.as_deref(), &key, &value)
}

#[tauri::command]
fn delete_group_env(group_id: String, key: String) -> Result<Vec<String>, String> {
    groups::delete_variable(&group_id, &key)
}

#[tauri::command]
fn group_terminal_command(group_id: String, for_script: Option<bool>) -> Result<String, String> {
    group_terminal::command(&group_id, for_script.unwrap_or(false))
}

#[tauri::command]
async fn open_group_terminal(group_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || group_terminal::open(&group_id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn copy_text(window: tauri::WebviewWindow, text: String) -> Result<(), String> {
    #[cfg(windows)]
    return windows::copy_text(window.hwnd().map_err(|error| error.to_string())?.0, &text);

    #[cfg(not(windows))]
    let _ = window;
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
        use objc2_foundation::NSString;

        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        if pasteboard.setString_forType(&NSString::from_str(&text), unsafe {
            NSPasteboardTypeString
        }) {
            return Ok(());
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = text;
    #[cfg(not(windows))]
    Err("写入剪贴板失败。".into())
}

pub fn run_cli() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    let subcommand = args.next()?;
    let result = if subcommand == group_terminal::SHELL_COMMAND || subcommand == "shell" {
        let id = match (
            args.next().and_then(|id| id.into_string().ok()),
            args.next(),
        ) {
            (Some(id), None) => id,
            _ => {
                eprintln!("请从 EnvMaster 复制完整的分组终端命令。");
                return Some(2);
            }
        };
        group_terminal::run(&id).map(|status| status.code().unwrap_or(1))
    } else if subcommand == group_terminal::RUN_COMMAND {
        let id = args.next().and_then(|id| id.into_string().ok());
        let separator = args.next();
        let program = args.next();
        match (id, separator, program) {
            (Some(id), Some(separator), Some(program))
                if separator == "--" && !program.is_empty() =>
            {
                group_terminal::run_program(&id, &program, args)
            }
            _ => {
                eprintln!("用法：envmaster group-run <分组 ID> -- <启动命令> [参数...]");
                return Some(2);
            }
        }
    } else if subcommand == agent_cli::COMMAND {
        return Some(agent_cli::run(args));
    } else if subcommand == agent_input::COMMAND {
        return Some(agent_input::run(args));
    } else if subcommand == agent_cli::RUN_COMMAND {
        let separator = args.next();
        let program = args.next();
        match (separator, program) {
            (Some(separator), Some(program)) if separator == "--" && !program.is_empty() => {
                agent_cli::run_project(&program, args)
            }
            _ => {
                eprintln!("Usage: envmaster project-run -- <PROGRAM> [ARGS...]");
                return Some(2);
            }
        }
    } else {
        return None;
    };
    Some(match result {
        Ok(status) => status,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_user_env,
            get_user_env,
            set_user_env,
            delete_user_env,
            #[cfg(not(windows))]
            zsh_integration_status,
            #[cfg(not(windows))]
            set_zsh_integration,
            list_groups,
            create_group,
            rename_group,
            delete_group,
            list_group_env,
            get_group_env,
            set_group_env,
            delete_group_env,
            group_terminal_command,
            open_group_terminal,
            copy_text,
            agent_skill::agent_skill_status,
            agent_skill::install_agent_skill,
            updates::app_update_source,
            updates::check_app_update,
            updates::open_update_download,
        ])
        .run(context())
        .expect("error while running tauri application");
}

fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}
