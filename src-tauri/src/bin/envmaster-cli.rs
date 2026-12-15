fn main() {
    let status = envmaster_lib::run_cli().unwrap_or_else(|| {
        eprintln!("Usage: envmaster-cli <agent | group-shell | group-run | project-run> ...");
        2
    });
    std::process::exit(status);
}
