// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Some(status) = envmaster_lib::run_cli() {
        std::process::exit(status);
    }
    envmaster_lib::run()
}
