use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;

use crate::files::create_private;

const SKILL: &[u8] = include_bytes!("../../skills/envmaster/SKILL.md");
const DESTINATIONS: [(&str, &str); 2] = [
    ("Codex", ".agents/skills"),
    ("Claude Code", ".claude/skills"),
];

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "state", content = "error", rename_all = "snake_case")]
enum SkillState {
    Missing,
    Installed,
    Conflict,
    Failed(String),
}

#[derive(Serialize)]
pub(crate) struct SkillInstallation {
    client: &'static str,
    directory: String,
    #[serde(flatten)]
    state: SkillState,
}

#[tauri::command]
pub(crate) fn agent_skill_status() -> Result<[SkillInstallation; 2], String> {
    with_home(inspect)
}

#[tauri::command]
pub(crate) fn install_agent_skill() -> Result<[SkillInstallation; 2], String> {
    with_home(install)
}

fn with_home(
    operation: fn(&Path) -> io::Result<SkillState>,
) -> Result<[SkillInstallation; 2], String> {
    let home = dirs::home_dir().ok_or("无法找到用户目录。")?;
    Ok(for_destinations(&home, operation))
}

fn for_destinations(
    home: &Path,
    operation: fn(&Path) -> io::Result<SkillState>,
) -> [SkillInstallation; 2] {
    DESTINATIONS.map(|(client, directory)| SkillInstallation {
        client,
        directory: format!("~/{directory}"),
        state: operation(&home.join(directory).join("envmaster").join("SKILL.md"))
            .unwrap_or_else(|error| SkillState::Failed(error.to_string())),
    })
}

fn inspect(path: &Path) -> io::Result<SkillState> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(SkillState::Missing),
        Err(error) => return Err(error),
    };
    // Leave any user-managed file or symbolic link in place.
    if metadata.is_file() && metadata.len() == SKILL.len() as u64 && fs::read(path)? == SKILL {
        return Ok(SkillState::Installed);
    }
    Ok(SkillState::Conflict)
}

fn install(path: &Path) -> io::Result<SkillState> {
    let state = inspect(path)?;
    if state != SkillState::Missing {
        return Ok(state);
    }
    fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    match create_private(path, SKILL) {
        Ok(()) => Ok(SkillState::Installed),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => inspect(path),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn installs_both_clients_and_preserves_existing_skills() {
        let home = std::env::temp_dir().join(format!("envmaster-skills-{}", uuid::Uuid::new_v4()));
        let codex = home.join(".agents/skills/envmaster/SKILL.md");
        let claude = home.join(".claude/skills/envmaster/SKILL.md");
        assert!(for_destinations(&home, inspect)
            .iter()
            .all(|result| result.state == SkillState::Missing));
        let result = for_destinations(&home, install);
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            json!([
                { "client": "Codex", "directory": "~/.agents/skills", "state": "installed" },
                { "client": "Claude Code", "directory": "~/.claude/skills", "state": "installed" }
            ])
        );
        assert_eq!(fs::read(&codex).unwrap(), SKILL);
        assert_eq!(fs::read(&claude).unwrap(), SKILL);
        assert!(for_destinations(&home, install)
            .iter()
            .all(|result| result.state == SkillState::Installed));

        fs::write(&codex, b"custom skill").unwrap();
        fs::remove_file(&claude).unwrap();
        let [codex_result, claude_result] = for_destinations(&home, install);
        assert_eq!(codex_result.state, SkillState::Conflict);
        assert_eq!(fs::read(&codex).unwrap(), b"custom skill");
        assert_eq!(claude_result.state, SkillState::Installed);

        fs::remove_dir_all(home.join(".agents")).unwrap();
        fs::write(home.join(".agents"), b"blocked directory").unwrap();
        fs::remove_file(&claude).unwrap();
        let [codex_result, claude_result] = for_destinations(&home, install);
        assert!(matches!(codex_result.state, SkillState::Failed(_)));
        assert_eq!(claude_result.state, SkillState::Installed);
        fs::remove_dir_all(home).unwrap();
    }
}
