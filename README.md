# EnvMaster

EnvMaster 是一个管理当前 macOS 用户环境变量的图形化工具。变量以明文保存在用户目录下的 `~/.envmaster`，数据文件权限限于当前用户。

- **全局变量**适合各个项目都要用的值。启用终端加载后，当前用户新开的交互式 zsh 会通过启动配置加载这些变量，EnvMaster 退出后仍有效。
- **分组变量**适合不同项目或环境。选中分组，点击「在终端打开」，或把命令复制到终端运行。分组会话继承终端已有的环境，同名变量优先使用分组值。输入 `exit` 即可退出分组会话。
- 项目通过语言自身的环境变量 API 读取，例如 `process.env.API_KEY` 或 `os.environ["API_KEY"]`。

全局变量存入 `environment.zsh`，分组存入 `groups.json`。上一版项目式管理器留下的明文项目会在首次使用时作为分组载入。仓库扫描只会看到仓库文件。由已加载变量的终端启动的工具可以继承对应变量，具有用户目录访问权限的工具也可以访问这些数据文件。

## 从项目脚本加载分组

在 EnvMaster 选中分组并点击「复制脚本前缀」，把前缀放在 `package.json` 中原来的启动命令之前，保留 `--` 后的空格。例如，应用装在「应用程序」里的 macOS 项目可以这样配置：

```json
{
  "scripts": {
    "dev": "'/Applications/EnvMaster.app/Contents/MacOS/envmaster' group-run '分组ID' -- cross-env NODE_ENV=development nodemon --exec ts-node --files src/main.ts"
  }
}
```

在终端执行 `yarn dev`，或从 IDE 的 npm 运行配置启动 `dev`。每次启动都会读取组内的最新变量，保留项目目录和 IDE 传入的环境。同名变量优先使用组内的值，之后 `cross-env` 仍会设定 `NODE_ENV`。脚本中只需应用路径和分组 ID，变量值由 EnvMaster 管理。

团队共享 `package.json` 时，可以保留原来的 `dev`，再用 `dev:envmaster` 作为本机调试入口。将示例里的 `'分组ID'` 换成 `\"$ENVMASTER_GROUP_ID\"`，并在 IDE 的本地运行配置中设置 `ENVMASTER_GROUP_ID`，每台 Mac 就能选用自己的分组。

## 让 AI 引导配置环境变量

首次打开 EnvMaster 时，主界面会提示安装 [envmaster Skill](skills/envmaster/SKILL.md)。也可以在「设置 → AI Skill」点击「一键安装」。应用会将内置 Skill 写入 `~/.agents/skills/envmaster/SKILL.md`（Codex）和 `~/.claude/skills/envmaster/SKILL.md`（Claude Code）。原样安装的旧版内置 Skill 可在这里点击「更新 Skill」，自行修改过的 Skill 会保留。其他客户端可以手动复制 `EnvMaster.app/Contents/Resources/skills/envmaster` 到相应的 Skill 目录。

安装或更新后，在项目目录打开新的 AI 会话，从设置复制试用指令。AI 会和你确认要配的变量及分组，再打开 EnvMaster 的本机录入窗口。你在窗口里填写密钥，AI 可以查询保存状态。密钥无需发送到对话中。EnvMaster 以明文保存变量，有权访问用户文件或继承这些变量的进程仍可读取实际值。

也可以手动运行以下命令。示例使用默认安装路径。如果已把 `envmaster` 加入 PATH，可直接使用命令名。

```sh
em=/Applications/EnvMaster.app/Contents/MacOS/envmaster

# 全局变量可从任意目录管理
"$em" agent check --global LOG_LEVEL STRIPE_SECRET_KEY
"$em" agent set --global LOG_LEVEL debug
"$em" agent prompt --global STRIPE_SECRET_KEY

# 在项目目录运行以下命令
"$em" agent groups
"$em" agent current-group
# 没有合适的分组时，创建后使用返回的 ID
"$em" agent create-group '项目名 · 本地开发'
"$em" agent bind '替换为分组ID'
"$em" agent check LOG_LEVEL STRIPE_SECRET_KEY
"$em" agent set LOG_LEVEL debug
"$em" agent prompt STRIPE_SECRET_KEY
```

- 每个本地 Git 工作副本绑定一个分组，在仓库子目录也能使用。对于非 Git 项目，在项目根目录绑定，子目录会使用最近的绑定。用 `bind` 可切换分组。绑定保存在 `~/.envmaster/project-bindings.json`。
- `check` 返回 JSON，只包含变量名和 `configured`（已保存非空值）、`empty` 或 `missing` 状态。省略变量名时列出所选范围的所有已保存变量。项目查询读取绑定分组，全局查询使用 `--global`。
- `set` 用于已知的普通配置，遇到已有变量会报错。需要填密钥时，`prompt` 会打开 EnvMaster 录入窗口，可补充空值或新增变量。录入完成后再查一次状态。
- 启用「终端加载」后，新开的交互式 zsh 会读取全局变量。需要加载分组时，在本机用 `"$em" project-run -- npm run dev` 启动，把 `npm run dev` 换成项目原有的启动命令。

## 发布应用更新

安装包发布到 [envmaster-releases](https://github.com/Jarvis2018/envmaster-releases/releases)，客户端从 [GitHub Gist](https://gist.github.com/Jarvis2018/633b335ea0c208d644a8273f0696e2dd) 读取 `update.json`。清单示例：

```json
{
  "version": "0.3.0",
  "minimumSupportedVersion": "0.2.0",
  "downloadUrl": "https://github.com/Jarvis2018/envmaster-releases/releases/download/v0.3.0/EnvMaster_0.3.0_universal.dmg",
  "notes": "更新说明"
}
```

打包前确认 `src-tauri/tauri.conf.json` 的 `plugins.envmasterUpdates.feedUrl` 指向不带提交哈希的 Raw 地址。每次发版先把 DMG 上传到 GitHub Release 并确认能下载，再编辑同一份 Gist。已接入该地址的客户端会读取新的清单。

- `version` 是可下载的最新版本，须与 DMG 中的版本一致。`notes` 可以省略。
- `minimumSupportedVersion` 可以省略。已安装版本低于它时，应用联网检查到新版后会显示强制更新弹窗。将最低支持版本设为最新版本，可以要求所有旧版升级。
- 「设置 → 检查更新」会显示普通更新，用户可以选「稍后」。应用启动时也会检查强制更新。检查服务不可达时，应用仍可启动。
- 下载按钮会在浏览器打开 GitHub Release 的 DMG。退出应用，安装新版后再打开。关闭弹窗和退出应用是独立操作。

## 开发

```sh
npm ci
npm run tauri dev
npm run tauri build
```

## 许可证

EnvMaster 源代码采用 [MIT 许可证](LICENSE)。仓库中的 Lucide 图标采用 [ISC 许可证](public/icons/lucide/LICENSE.txt)。
