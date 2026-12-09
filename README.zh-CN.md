<div align="center">

<img src="public/logo.svg" alt="EnvMaster 图标" width="96" height="96">

# EnvMaster

**用图形界面管理 Mac 上的全局环境变量，并为各个项目建立独立分组。**

![macOS 12 或更高版本](https://img.shields.io/badge/macOS-12%2B-315a30)
[![MIT 许可证](https://img.shields.io/badge/license-MIT-315a30)](LICENSE)

**[官网](https://jarvis2018.github.io/envmaster/)** · **[下载](https://github.com/Jarvis2018/envmaster-releases/releases/latest)** · **[快速开始](#快速开始)** · **[AI 配置](#ai-配置)** · **[开发](#开发)**

[English](README.md) · 简体中文

</div>

```mermaid
flowchart LR
    global["全局变量"] -->|"启用终端加载"| zsh["新开的交互式 zsh 会话"]
    group["分组变量"] --> terminal["以该分组打开的终端"]
    group --> command["项目脚本或命令"]
```

## 快速开始

1. 从[下载页](https://github.com/Jarvis2018/envmaster-releases/releases/latest)获取通用 `.dmg`，打开后将 EnvMaster 拖入「应用程序」。支持 macOS 12 或更高版本，适用于 Apple 芯片和 Intel Mac。
2. 多个项目共用的配置可以添加到「全局变量」。点击「启用终端加载」后，新开的 zsh 会加载这些变量，EnvMaster 退出后仍有效。
3. 针对单个项目或环境，新建「分组」并添加变量，然后点击「在终端打开」。也可以用「复制终端命令」在已有终端里启动会话。分组会继承当前的环境，同名变量优先使用分组值。输入 `exit` 即可退出分组会话。

程序使用各自的环境变量 API 读取变量，例如 Node.js 的 `process.env.API_KEY` 或 Python 的 `os.environ["API_KEY"]`。

## 从项目脚本加载分组

在 EnvMaster 中选中分组，点击「复制脚本前缀」，贴到 `package.json` 的启动命令前，保留 `--` 后的空格。每次启动都会读取分组的最新值。

团队共享 `package.json` 时，可以保留原有 `dev` 命令，并通过 `ENVMASTER_GROUP_ID` 为每台 Mac 选择分组。在本地终端或 IDE 的运行配置中设置这个变量，再运行 `npm run dev:envmaster`。

```json
{
  "scripts": {
    "dev": "vite",
    "dev:envmaster": "'/Applications/EnvMaster.app/Contents/MacOS/envmaster' group-run \"$ENVMASTER_GROUP_ID\" -- vite"
  }
}
```

## AI 配置

1. 在 EnvMaster 打开「设置 → AI Skill」，点击「一键安装」。EnvMaster 会将内置 [Skill](skills/envmaster/SKILL.md) 安装到 Codex 的 `~/.agents/skills/envmaster` 和 Claude Code 的 `~/.claude/skills/envmaster`。其他客户端可以手动复制 `EnvMaster.app/Contents/Resources/skills/envmaster` 到相应的 Skill 目录。
2. 点击「复制试用指令」，将内容粘贴到项目目录中的新 AI 会话。AI 会协助确认需要配置的变量和分组。
3. 在 EnvMaster 的本机录入窗口填写密钥。AI 可以查询保存状态。

<details>
<summary>通过命令行配置变量</summary>

```sh
em=/Applications/EnvMaster.app/Contents/MacOS/envmaster

# 全局变量可从任意目录管理
"$em" agent check --global LOG_LEVEL STRIPE_SECRET_KEY
"$em" agent set --global LOG_LEVEL debug
"$em" agent prompt --global STRIPE_SECRET_KEY

# 在项目目录运行以下命令
"$em" agent groups
"$em" agent current-group
"$em" agent create-group '项目名 · 本地开发' # 需要新分组时执行
"$em" agent bind '<分组ID>'
"$em" agent check LOG_LEVEL STRIPE_SECRET_KEY
"$em" agent set LOG_LEVEL debug
"$em" agent prompt STRIPE_SECRET_KEY
"$em" project-run -- npm run dev
```

`bind` 将分组绑定到当前 Git 工作副本。对于其他项目，绑定到运行命令的目录。子目录会继承绑定。`check` 返回 JSON，包含指定变量的名称和 `configured`（已保存非空值）、`empty` 或 `missing` 状态。省略变量名时，列出所选范围内的已保存变量。`set` 可新增普通配置，`prompt` 会打开本机录入窗口，填写尚未保存或为空的变量。

</details>

## 本地存储

全局变量、分组和项目绑定分别保存在 `~/.envmaster` 下的 `environment.zsh`、`groups.json` 和 `project-bindings.json`。旧版的项目式配置会导入为分组。变量以明文保存，数据文件权限限于当前用户。以该用户身份运行的工具可以读取这些文件或继承相应的变量。

## 开发

在 macOS 上安装 Node.js（含 npm）、Rust 和 Xcode Command Line Tools，再到仓库根目录执行以下命令。

```sh
npm ci
npm run tauri dev
npm run tauri build
```

## 许可证

EnvMaster 源代码采用 [MIT 许可证](LICENSE)。仓库中的 Lucide 图标采用 [ISC 许可证](public/icons/lucide/LICENSE.txt)。
