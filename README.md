<div align="center">

<img src="public/logo.svg" alt="EnvMaster icon" width="96" height="96">

# EnvMaster

**A macOS app for managing global and per-project environment variables.**

![macOS 12 or later](https://img.shields.io/badge/macOS-12%2B-315a30)
[![MIT License](https://img.shields.io/badge/license-MIT-315a30)](LICENSE)

**[Website](https://jarvis2018.github.io/envmaster/)** · **[Download](https://github.com/Jarvis2018/envmaster-releases/releases/latest)** · **[Quick start](#quick-start)** · **[AI setup](#ai-setup)** · **[Development](#development)**

English · [简体中文](README.zh-CN.md)

</div>

```mermaid
flowchart LR
    global["Global variables"] -->|"Automatic loading enabled"| zsh["New interactive zsh sessions"]
    group["Group variables"] --> terminal["Terminal session opened with the group"]
    group --> command["Project script or command"]
```

## Quick start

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

EnvMaster stores global variables in `environment.zsh`, groups in `groups.json`, and project bindings in `project-bindings.json`, all under `~/.envmaster`. Older project-based configurations are imported as groups. Values are stored in plaintext. File permissions restrict access to the current user, and tools running as that user can read the files or inherit the loaded variables.

## Development

Install Node.js with npm, Rust, and the Xcode Command Line Tools on macOS, then run the following commands from the repository root.

```sh
npm ci
npm run tauri dev
npm run tauri build
```

## License

EnvMaster is available under the [MIT License](LICENSE). The bundled Lucide icons use the [ISC License](public/icons/lucide/LICENSE.txt).
