<div align="center">

<img src="public/logo.svg" alt="EnvMaster icon" width="96" height="96">

# EnvMaster

**Manage global and per-project environment variables on Windows and macOS.**

![macOS 12 or later](https://img.shields.io/badge/macOS-12%2B-315a30)
![Windows 10 and 11 x64](https://img.shields.io/badge/Windows-10%2F11%20x64-315a30)
[![MIT License](https://img.shields.io/badge/license-MIT-315a30)](LICENSE)

**[Website](https://jarvis2018.github.io/envmaster/)** · **[macOS download](https://github.com/Jarvis2018/envmaster-releases/releases/latest)** · **[Windows](#windows-10-and-11-x64)** · **[AI setup](#ai-setup)** · **[Development](#development)**

English · [简体中文](README.zh-CN.md)

</div>

<p align="center">
  <img src="docs/assets/envmaster-app.png" alt="EnvMaster showing a project group and its environment variables" width="900">
</p>

## Quick start

### Windows 10 and 11 (x64)

1. Run `EnvMaster_*_x64-setup.exe` from the **EnvMaster-Windows-x64** artifact in the [Windows installer workflow](https://github.com/Jarvis2018/envmaster/actions/workflows/windows.yml), or build it using the instructions below. The installer embeds WebView2 for offline setup and installs for the current user.
2. **Global variables** shows your Windows user environment variables. Saving writes to `HKEY_CURRENT_USER\Environment`. Reopen terminals and apps from the Start menu to pick up changes.
3. Select a group and choose **Open PowerShell** to start a session with its variables. **Copy PowerShell command** works in an existing PowerShell session. **Copy script prefix** targets npm's default Windows script shell, `cmd.exe`.

### macOS

1. Download the universal `.dmg` from the [download page](https://github.com/Jarvis2018/envmaster-releases/releases/latest) and drag EnvMaster to **Applications**. It supports macOS 12 or later on Apple silicon and Intel.
2. For settings you share across projects, add a variable under **Global variables**, select **Enable automatic loading**, and open a new zsh session. Loading continues after you quit EnvMaster.
3. For project-specific settings, create a **group**, add your variables, and choose **Open in Terminal**. To use an existing terminal window, choose **Copy Terminal command** and run it there. The group inherits the shell environment and takes precedence for matching names. Run `exit` to leave the group session.

Programs read variables through their usual APIs, such as `process.env.API_KEY` in Node.js or `os.environ["API_KEY"]` in Python.

## Load a group from a project script

Select a group in EnvMaster and choose **Copy script prefix**. Paste it before the start command in `package.json`, including the space after `--`. EnvMaster reads the latest group values on every launch.

For a shared project, keep the usual `dev` script and give each Mac its own group through `ENVMASTER_GROUP_ID`. Set it in your local terminal or IDE run configuration before running `npm run dev:envmaster`.

```json
{
  "scripts": {
    "dev": "vite",
    "dev:envmaster": "'/Applications/EnvMaster.app/Contents/MacOS/envmaster' group-run \"$ENVMASTER_GROUP_ID\" -- vite"
  }
}
```

## AI setup

1. In EnvMaster, open **Settings → AI skill** and select **Install skill**. EnvMaster copies the bundled [skill](skills/envmaster/SKILL.md) to `~/.agents/skills/envmaster` for Codex and `~/.claude/skills/envmaster` for Claude Code. For other clients, copy `EnvMaster.app/Contents/Resources/skills/envmaster` to the client’s skill directory.
2. Select **Copy example prompt** and paste it into a new AI session in your project directory. Your assistant helps identify the required variables and the group to use.
3. Enter the secret in the EnvMaster window. The assistant can query whether it was saved.

<details>
<summary>Set up variables from the command line</summary>

On Windows, use `& "$env:LOCALAPPDATA\EnvMaster\envmaster-cli.exe"` in PowerShell in place of `"$em"` below. Adjust the path for a custom installation.

```sh
em=/Applications/EnvMaster.app/Contents/MacOS/envmaster

# Manage global variables from any directory
"$em" agent check --global LOG_LEVEL STRIPE_SECRET_KEY
"$em" agent set --global LOG_LEVEL debug
"$em" agent prompt --global STRIPE_SECRET_KEY

# Run these commands from your project directory
"$em" agent groups
"$em" agent current-group
"$em" agent create-group 'Project · Local development' # If you need a new group
"$em" agent bind '<group-id>'
"$em" agent check LOG_LEVEL STRIPE_SECRET_KEY
"$em" agent set LOG_LEVEL debug
"$em" agent prompt STRIPE_SECRET_KEY
"$em" project-run -- npm run dev
```

`bind` links the group to the current Git checkout or, for other projects, to the directory where the command runs. The binding applies in subdirectories. `check` returns each requested variable name and its `configured`, `empty`, or `missing` status in JSON. Run `check` without names to list saved variables in the selected scope. `set` adds a new value for ordinary settings. `prompt` opens the local input window for a missing or empty value.

</details>

## Local storage

EnvMaster stores groups and project bindings in `groups.json` and `project-bindings.json` under `~/.envmaster` (`%USERPROFILE%\.envmaster` on Windows). Older project-based configurations are imported as groups. Global variables are stored in the Windows user environment or, on macOS, in `~/.envmaster/environment.zsh`. Values are stored in plaintext and can be read by tools with access to your account.

## Development

Install Node.js with npm, Rust, and the Xcode Command Line Tools on macOS, then run the following commands from the repository root.

```sh
npm ci
npm run tauri dev
npm run tauri build
```

On Windows, install Node.js with npm, Rust, WebView2, and the Microsoft C++ Build Tools with **Desktop development with C++**. Run `npm ci` and `npm run tauri build -- --target x86_64-pc-windows-msvc`. The installer is written to `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`. For `npm run tauri dev`, first run `npm run build` and `cargo build --manifest-path src-tauri/Cargo.toml --features windows-cli --bin envmaster-cli` if you want to run copied CLI commands.

## License

EnvMaster is available under the [MIT License](LICENSE). The bundled Lucide icons use the [ISC License](public/icons/lucide/LICENSE.txt).
