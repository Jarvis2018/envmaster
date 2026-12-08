use serde::Serialize;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::user_env::ENV_FILE;

const BEGIN: &str = "# >>> EnvMaster user environment >>>";
const BEGIN_AFTER_NEWLINE: &str = "# >>> EnvMaster user environment (append) >>>";
const BEGIN_AFTER_PARTIAL_LINE: &str = "# >>> EnvMaster user environment (append at EOF) >>>";
const END: &str = "# <<< EnvMaster user environment <<<";
const INVALID_BLOCK: &str = "zsh 配置中的 EnvMaster 区块已被修改，请检查该配置后重试。";
const CONFIG_CHANGED: &str = "zsh 配置已在其他地方修改，请重试。";

#[derive(Serialize)]
pub struct IntegrationStatus {
    enabled: bool,
    path: String,
}

pub fn status() -> Result<IntegrationStatus, String> {
    let (home, profile) = paths()?;
    status_at(&home, &profile)
}

pub fn configure(enabled: bool) -> Result<IntegrationStatus, String> {
    let (home, profile) = paths()?;
    configure_at(&home, &profile, enabled)
}

fn paths() -> Result<(PathBuf, PathBuf), String> {
    let home = dirs::home_dir().ok_or("无法找到用户目录。")?;
    let startup_dir = match std::env::var_os("ZDOTDIR") {
        Some(directory) => PathBuf::from(directory),
        None => home.clone(),
    };
    if !startup_dir.is_absolute() {
        return Err("ZDOTDIR 应为绝对路径才能配置 zsh 自动加载。".into());
    }
    Ok((home, startup_dir.join(".zshrc")))
}

fn status_at(home: &Path, profile: &Path) -> Result<IntegrationStatus, String> {
    let profile_file = Profile::read(profile)?;
    let body = source_body(home)?;
    let enabled = managed_block(&profile_file.content, &body)?.is_some();
    Ok(IntegrationStatus {
        enabled,
        path: profile.display().to_string(),
    })
}

fn configure_at(home: &Path, profile: &Path, enabled: bool) -> Result<IntegrationStatus, String> {
    let _lock = lock_configuration(home)?;
    let current = Profile::read(profile)?;
    let body = source_body(home)?;
    let block = managed_block(&current.content, &body)?;
    if block.is_some() != enabled {
        let updated = if let Some(range) = block {
            let mut updated = current.content.clone();
            updated.drain(range);
            updated
        } else {
            append_block(&current.content, &body)
        };
        current.replace(profile, &updated)?;
    }
    Ok(IntegrationStatus {
        enabled,
        path: profile.display().to_string(),
    })
}

fn source_body(home: &Path) -> Result<String, String> {
    let directory = home.join(".envmaster");
    let environment = directory.join(ENV_FILE);
    let directory = quote(&directory)?;
    let path = quote(&environment)?;
    Ok(format!(
        "() {{\n  \\builtin setopt LOCAL_OPTIONS\n  \\builtin unsetopt XTRACE VERBOSE\n  if [[ ! -h {directory} && -f {path} && ! -h {path} && -r {path} ]]; then\n    \\builtin source {path} || \\builtin true\n  fi\n}}\n"
    ))
}

fn quote(path: &Path) -> Result<String, String> {
    let path = path.to_str().ok_or("用户目录路径无法写入 zsh 配置。")?;
    Ok(format!("'{}'", path.replace('\'', "'\\''")))
}

fn append_block(original: &[u8], body: &str) -> Vec<u8> {
    let (separator, start) = if original.is_empty() {
        ("", BEGIN)
    } else if original.ends_with(b"\n") {
        ("\n", BEGIN_AFTER_NEWLINE)
    } else {
        ("\n\n", BEGIN_AFTER_PARTIAL_LINE)
    };
    let mut output = original.to_vec();
    output.extend_from_slice(format!("{separator}{start}\n{body}{END}\n").as_bytes());
    output
}

fn managed_block(content: &[u8], body: &str) -> Result<Option<std::ops::Range<usize>>, String> {
    let mut begin = None;
    let mut closed = None;
    let mut position = 0;
    for line in content.split_inclusive(|byte| *byte == b'\n') {
        let line_start = position;
        position += line.len();
        let marker = line.strip_suffix(b"\n").unwrap_or(line);
        let marker = marker.strip_suffix(b"\r").unwrap_or(marker);
        let padding = match marker {
            marker if marker == BEGIN.as_bytes() => Some(0),
            marker if marker == BEGIN_AFTER_NEWLINE.as_bytes() => Some(1),
            marker if marker == BEGIN_AFTER_PARTIAL_LINE.as_bytes() => Some(2),
            _ => None,
        };
        if let Some(padding) = padding {
            if begin.is_some() || closed.is_some() {
                return Err(INVALID_BLOCK.into());
            }
            // A leading empty line could have been removed by the user after installation.
            let start = line_start
                - content[..line_start]
                    .iter()
                    .rev()
                    .take(padding)
                    .take_while(|byte| **byte == b'\n')
                    .count();
            begin = Some((start, position));
        } else if marker == END.as_bytes() {
            let (start, body_start) = begin.take().ok_or(INVALID_BLOCK)?;
            if content[body_start..line_start] != *body.as_bytes() {
                return Err(INVALID_BLOCK.into());
            }
            closed = Some(start..position);
        }
    }
    if begin.is_some() {
        return Err(INVALID_BLOCK.into());
    }
    Ok(closed)
}

fn lock_configuration(home: &Path) -> Result<File, String> {
    let root = home.join(".envmaster");
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    match builder.create(&root) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(io_error(&root, error)),
    }
    if !fs::symlink_metadata(&root)
        .map_err(|error| io_error(&root, error))?
        .is_dir()
    {
        return Err("EnvMaster 的用户数据路径必须是目录。".into());
    }
    let path = root.join("zsh-integration.lock");
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        _ => return Err("无法访问 EnvMaster 的 zsh 配置锁。".into()),
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    options.mode(0o600);
    let file = options
        .open(&path)
        .map_err(|error| io_error(&path, error))?;
    file.lock().map_err(|error| io_error(&path, error))?;
    Ok(file)
}

struct Profile {
    target: PathBuf,
    content: Vec<u8>,
    metadata: Option<Metadata>,
}

impl Profile {
    fn read(profile: &Path) -> Result<Self, String> {
        let parent = profile.parent().ok_or("无法定位 zsh 配置目录。")?;
        let parent = parent
            .canonicalize()
            .map_err(|error| io_error(parent, error))?;
        let config = parent.join(".zshrc");
        let target = match fs::symlink_metadata(&config) {
            Ok(metadata) if metadata.file_type().is_symlink() => config
                .canonicalize()
                .map_err(|error| io_error(profile, error))?,
            Ok(_) => config,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    target: config,
                    content: Vec::new(),
                    metadata: None,
                });
            }
            Err(error) => return Err(io_error(profile, error)),
        };
        let metadata = fs::metadata(&target).map_err(|error| io_error(profile, error))?;
        if !metadata.is_file() {
            return Err("zsh 配置路径必须指向普通文件。".into());
        }
        let content = fs::read(&target).map_err(|error| io_error(profile, error))?;
        Ok(Self {
            target,
            content,
            metadata: Some(metadata),
        })
    }

    fn replace(&self, profile: &Path, updated: &[u8]) -> Result<(), String> {
        let parent = self.target.parent().ok_or("无法定位 zsh 配置目录。")?;
        let temporary = parent.join(format!(".envmaster-{}.tmp", uuid::Uuid::new_v4()));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        options.mode(0o600);
        let fail = |error| io_error(profile, error);
        let mut file = options.open(&temporary).map_err(fail)?;
        let result = (|| {
            file.write_all(updated).map_err(fail)?;
            if let Some(metadata) = &self.metadata {
                file.set_permissions(metadata.permissions()).map_err(fail)?;
            }
            file.sync_all().map_err(fail)?;
            let current = Self::read(profile)?;
            if self.target != current.target
                || self.content != current.content
                || !same_metadata(self.metadata.as_ref(), current.metadata.as_ref())
            {
                return Err(CONFIG_CHANGED.into());
            }
            if self.metadata.is_some() {
                fs::rename(&temporary, &self.target).map_err(fail)?;
            } else {
                fs::hard_link(&temporary, &self.target).map_err(|error| {
                    if error.kind() == io::ErrorKind::AlreadyExists {
                        CONFIG_CHANGED.into()
                    } else {
                        fail(error)
                    }
                })?;
            }
            Ok(())
        })();
        let _ = fs::remove_file(&temporary);
        result
    }
}

fn same_metadata(before: Option<&Metadata>, after: Option<&Metadata>) -> bool {
    match (before, after) {
        (None, None) => true,
        (Some(before), Some(after)) => {
            #[cfg(unix)]
            {
                before.dev() == after.dev()
                    && before.ino() == after.ino()
                    && before.mode() == after.mode()
                    && before.ctime() == after.ctime()
                    && before.ctime_nsec() == after.ctime_nsec()
            }
            #[cfg(not(unix))]
            {
                before.modified().ok() == after.modified().ok()
                    && before.permissions().readonly() == after.permissions().readonly()
            }
        }
        _ => false,
    }
}

fn io_error(path: &Path, error: io::Error) -> String {
    format!("无法访问 {}：{error}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let home =
                std::env::temp_dir().join(format!("envmaster-zsh '{}' ", uuid::Uuid::new_v4()));
            fs::create_dir(&home).unwrap();
            Self(home)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn zsh_loads_only_the_reference_and_keeps_values_out_of_startup_trace() {
        let fixture = Fixture::new();
        let startup = fixture.0.join("zsh");
        fs::create_dir(&startup).unwrap();
        let profile = startup.join(".zshrc");
        let original = b"# user configuration\nset -xv";
        fs::write(&profile, original).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&profile, fs::Permissions::from_mode(0o640)).unwrap();

        assert!(!status_at(&fixture.0, &profile).unwrap().enabled);
        assert!(configure_at(&fixture.0, &profile, true).unwrap().enabled);
        let installation = fs::read(&profile).unwrap();
        assert!(installation.starts_with(original));
        assert!(!installation
            .windows(b"fixture-value".len())
            .any(|slice| slice == b"fixture-value"));
        assert!(configure_at(&fixture.0, &profile, true).unwrap().enabled);
        assert_eq!(fs::read(&profile).unwrap(), installation);

        let environment = fixture.0.join(".envmaster").join(ENV_FILE);
        fs::write(
            &environment,
            b"builtin typeset -gx -- $'ENVMASTER_SHELL_FIXTURE=fixture-value'\n",
        )
        .unwrap();
        let output = Command::new("/bin/zsh")
            .args([
                "-ic",
                "unsetopt XTRACE VERBOSE\n/usr/bin/printenv ENVMASTER_SHELL_FIXTURE",
            ])
            .env("ZDOTDIR", &startup)
            .env_remove("ENVMASTER_SHELL_FIXTURE")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"fixture-value\n");
        assert!(!String::from_utf8_lossy(&output.stderr).contains("fixture-value"));

        assert!(!configure_at(&fixture.0, &profile, false).unwrap().enabled);
        assert_eq!(fs::read(&profile).unwrap(), original);
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&profile).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert!(environment.exists());
    }

    #[test]
    fn malformed_markers_leave_profile_intact() {
        let fixture = Fixture::new();
        let profile = fixture.0.join(".zshrc");
        let original = format!("# before\n{BEGIN}\n# user changed this\n{END}\n# after\n");
        fs::write(&profile, &original).unwrap();
        assert!(status_at(&fixture.0, &profile).is_err());
        assert!(configure_at(&fixture.0, &profile, false).is_err());
        assert_eq!(fs::read_to_string(&profile).unwrap(), original);
    }

    #[cfg(unix)]
    #[test]
    fn edits_symlinked_profile_in_place_and_ignores_symlinked_value_file() {
        use std::os::unix::fs::symlink;

        let fixture = Fixture::new();
        let profile = fixture.0.join(".zshrc");
        let target = fixture.0.join("dotfiles-zsh");
        let original = b"# original\n";
        fs::write(&target, original).unwrap();
        symlink(&target, &profile).unwrap();
        assert!(configure_at(&fixture.0, &profile, true).unwrap().enabled);
        assert!(fs::symlink_metadata(&profile).unwrap().is_symlink());
        assert!(fs::read(&target).unwrap().starts_with(original));

        let replacement = fixture.0.join("other-script.zsh");
        let environment = fixture.0.join(".envmaster").join(ENV_FILE);
        fs::write(
            &replacement,
            b"builtin typeset -gx ENVMASTER_SHELL_FIXTURE=other-file\n",
        )
        .unwrap();
        symlink(&replacement, &environment).unwrap();
        let output = Command::new("/bin/zsh")
            .args(["-ic", "[[ -z ${ENVMASTER_SHELL_FIXTURE+x} ]]"])
            .env("ZDOTDIR", &fixture.0)
            .env_remove("ENVMASTER_SHELL_FIXTURE")
            .output()
            .unwrap();
        assert!(output.status.success());

        assert!(!configure_at(&fixture.0, &profile, false).unwrap().enabled);
        assert_eq!(fs::read(&target).unwrap(), original);
        assert!(fs::symlink_metadata(&profile).unwrap().is_symlink());
    }
}
