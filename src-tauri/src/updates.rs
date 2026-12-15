use semver::Version;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::process::{Command, Stdio};
use tauri::Url;

const FEED_KEY: &str = "envmasterUpdates";
const MAX_FEED_BYTES: u64 = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: String,
    minimum_supported_version: Option<String>,
    #[cfg(not(windows))]
    download_url: String,
    #[cfg(windows)]
    windows_download_url: Option<String>,
    #[serde(default)]
    notes: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    version: String,
    download_url: String,
    notes: String,
    required: bool,
}

#[tauri::command]
pub fn app_update_source(app: tauri::AppHandle) -> Option<String> {
    app.config().plugins.0.get(FEED_KEY)?["feedUrl"]
        .as_str()
        .filter(|source| !source.is_empty())
        .map(str::to_owned)
}

#[tauri::command]
pub async fn check_app_update(app: tauri::AppHandle) -> Result<Option<Release>, String> {
    let source = app_update_source(app.clone()).ok_or("更新地址尚未配置。")?;
    let current = app.package_info().version.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let url = gist_url(&source)?;
        let bytes = fetch_manifest(&url)?;
        let manifest = serde_json::from_slice(&bytes).map_err(|_| "更新清单的 JSON 格式无效。")?;
        release_for(&current, manifest)
    })
    .await
    .map_err(|_| "无法检查更新，请重试。")?
}

#[tauri::command]
pub fn open_update_download(download_url: String) -> Result<(), String> {
    let url = installer_url(&download_url)?;
    #[cfg(windows)]
    let opened = crate::windows::open_url(url.as_str());
    #[cfg(not(windows))]
    let opened = Command::new("/usr/bin/open")
        .arg(url.as_str())
        .status()
        .is_ok_and(|status| status.success());
    if opened {
        Ok(())
    } else {
        Err("无法打开下载地址。".into())
    }
}

fn fetch_manifest(url: &Url) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

        let mut command = Command::new(crate::windows::system_program("curl.exe"));
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    #[cfg(not(windows))]
    let mut command = Command::new("/usr/bin/curl");
    let mut fetch = command
        .args([
            "--disable",
            "--globoff",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "4",
            "--max-time",
            "10",
            "--header",
            "Cache-Control: no-cache",
            "--url",
            url.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法发起更新检查。")?;
    let mut bytes = Vec::new();
    let read = fetch
        .stdout
        .take()
        .unwrap()
        .take(MAX_FEED_BYTES + 1)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 > MAX_FEED_BYTES {
        let _ = fetch.kill();
        let _ = fetch.wait();
        return Err("无法读取更新清单，或清单超过 64 KB。".into());
    }
    if !fetch.wait().is_ok_and(|status| status.success()) {
        return Err("无法连接更新服务，请检查网络或更新地址后重试。".into());
    }
    Ok(bytes)
}

fn validated_url(value: &str, host: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some(host)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

fn gist_url(value: &str) -> Result<Url, String> {
    validated_url(value, "gist.githubusercontent.com")
        .filter(|url| {
            let path: Vec<_> = url.path().split('/').skip(1).collect();
            matches!(path.as_slice(), [owner, id, "raw", file]
                if !owner.is_empty() && !id.is_empty()
                    && id.bytes().all(|byte| byte.is_ascii_hexdigit()) && file.ends_with(".json"))
        })
        .ok_or_else(|| "更新地址须为不带修订号的 GitHub Gist Raw JSON 地址。".into())
}

fn installer_url(value: &str) -> Result<Url, String> {
    #[cfg(windows)]
    const EXTENSION: &str = ".exe";
    #[cfg(not(windows))]
    const EXTENSION: &str = ".dmg";
    validated_url(value, "github.com")
        .filter(|url| {
            let path: Vec<_> = url.path().split('/').skip(1).collect();
            matches!(path.as_slice(), [owner, repo, "releases", "download", tag, file]
                if !owner.is_empty() && !repo.is_empty() && !tag.is_empty() && file.ends_with(EXTENSION))
        })
        .ok_or_else(|| "安装包地址须为 GitHub Releases 上与当前系统匹配的 HTTPS 下载地址。".into())
}

fn release_for(current: &Version, manifest: Manifest) -> Result<Option<Release>, String> {
    let version = Version::parse(&manifest.version).map_err(|_| "更新清单的版本号无效。")?;
    let minimum = manifest
        .minimum_supported_version
        .as_deref()
        .map(Version::parse)
        .transpose()
        .map_err(|_| "更新清单的最低支持版本无效。")?;
    if minimum
        .as_ref()
        .is_some_and(|minimum| minimum.cmp_precedence(&version).is_gt())
    {
        return Err("最低支持版本不能高于最新版本。".into());
    }
    if !version.cmp_precedence(current).is_gt() {
        return Ok(None);
    }
    #[cfg(windows)]
    let Some(download_url) = manifest.windows_download_url else {
        return Ok(None);
    };
    #[cfg(not(windows))]
    let download_url = manifest.download_url;
    let download_url = installer_url(&download_url)?.into();
    Ok(Some(Release {
        version: manifest.version,
        download_url,
        notes: manifest.notes,
        required: minimum.is_some_and(|minimum| minimum.cmp_precedence(current).is_gt()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    const ASSET: &str = "https://github.com/sample/envmaster/releases/download/v0.2.10/EnvMaster.exe";
    #[cfg(not(windows))]
    const ASSET: &str = "https://github.com/sample/envmaster/releases/download/v0.2.10/EnvMaster.dmg";

    fn release(current: &str, minimum: Option<&str>) -> Result<Option<Release>, String> {
        release_for(
            &Version::parse(current).unwrap(),
            Manifest {
                version: "0.2.10".into(),
                minimum_supported_version: minimum.map(str::to_owned),
                #[cfg(not(windows))]
                download_url: ASSET.into(),
                #[cfg(windows)]
                windows_download_url: Some(ASSET.into()),
                notes: "修复问题".into(),
            },
        )
    }

    #[test]
    fn requires_an_update_only_below_the_minimum() {
        assert!(release("0.2.8", Some("0.2.9")).unwrap().unwrap().required);
        assert!(!release("0.2.9", Some("0.2.9")).unwrap().unwrap().required);
        assert!(!release("0.2.9", None).unwrap().unwrap().required);
        assert!(release("0.2.10+local", Some("0.2.9")).unwrap().is_none());
        assert!(release("0.3.0", Some("0.2.9")).unwrap().is_none());
        assert!(release("0.2.9", Some("0.3.0")).is_err());
    }

    #[test]
    fn restricts_update_urls_to_gist_raw_and_release_assets() {
        assert!(gist_url("https://gist.githubusercontent.com/user/abcd/raw/update.json").is_ok());
        assert!(
            gist_url("https://gist.githubusercontent.com/user/abcd/raw/00ab/update.json").is_err()
        );
        assert!(gist_url(
            "https://gist.githubusercontent.com.example.com/user/abcd/raw/update.json"
        )
        .is_err());
        assert!(installer_url(ASSET).is_ok());
        assert!(installer_url("https://github.com/user/repo/issues/1").is_err());
        assert!(installer_url("file:///Applications/EnvMaster.app").is_err());
    }
}
