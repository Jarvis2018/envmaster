import type { Language } from "./i18n";

// The Tauri commands return Chinese errors from the same backend used by the CLI.
// Translate the application text here and leave system diagnostics as provided.
const englishErrors = new Map([
  ["EnvMaster 的变量文件格式异常，无法读取或保存。", "EnvMaster can't read or save the variables file because its format is invalid."],
  ["找不到该变量。", "Variable not found."],
  ["无法找到用户目录。", "Couldn't find your home folder."],
  ["EnvMaster 的数据目录必须是实际的目录。", "EnvMaster's data folder must be a regular directory."],
  ["这个变量已存在。", "A variable with this name already exists."],
  ["请输入变量值。", "Enter a value."],
  ["变量名须以字母或下划线开头，且只包含英文字母、数字或下划线。", "Variable names must start with a letter or underscore and contain only English letters, digits, or underscores."],
  ["这个变量名由 zsh 或 EnvMaster 用于管理会话。", "This name is reserved by zsh or EnvMaster."],
  ["Windows 变量名不能为空，也不能包含等号或空字符。", "Windows variable names can't be empty or contain equals signs or null characters."],
  ["Windows 变量名不区分大小写。", "Windows variable names are case-insensitive."],
  ["这个变量名由 EnvMaster 用于管理会话。", "This name is reserved by EnvMaster."],
  ["变量值不能包含空字符。", "Variable values can't contain null characters."],
  ["EnvMaster 的变量数据必须是实际的文件。", "EnvMaster's variable data must be stored in a regular file."],
  ["找不到目标目录。", "Couldn't find the destination folder."],
  ["写入剪贴板失败。", "Couldn't copy to the clipboard."],
  ["无法打开终端。可将分组命令粘贴到终端运行。", "Couldn't open Terminal. You can copy the command and run it in Terminal yourself."],
  ["当前系统无法从 EnvMaster 打开 macOS 终端。", "EnvMaster can only open Terminal on macOS."],
  ["EnvMaster 的路径无法用于终端命令。", "EnvMaster's path can't be used in a Terminal command."],
  ["EnvMaster 的路径或分组 ID 无法用于 Windows 脚本命令。", "EnvMaster's path or the group ID can't be used in a Windows script command."],
  ["找不到该分组。", "Group not found."],
  ["无法读取 EnvMaster 的分组数据。", "Couldn't read EnvMaster's group data."],
  ["无法迁移旧版分组数据，请检查 EnvMaster 用户目录中的 data.json。", "Couldn't migrate group data. Check data.json in EnvMaster's data folder."],
  ["无法编码分组数据。", "Couldn't encode group data."],
  ["请输入分组名称。", "Enter a group name."],
  ["EnvMaster 的分组数据必须保存在实际的文件中。", "EnvMaster's group data must be stored in a regular file."],
  ["zsh 配置中的 EnvMaster 区块已被修改，请检查该配置后重试。", "The EnvMaster section of your zsh configuration has changed. Check the file and try again."],
  ["zsh 配置已在其他地方修改，请重试。", "Your zsh configuration was changed elsewhere. Try again."],
  ["ZDOTDIR 应为绝对路径才能配置 zsh 自动加载。", "ZDOTDIR must be an absolute path to set up automatic loading in zsh."],
  ["用户目录路径无法写入 zsh 配置。", "Couldn't write your home folder path to the zsh configuration."],
  ["EnvMaster 的用户数据路径必须是目录。", "EnvMaster's user data path must point to a directory."],
  ["无法访问 EnvMaster 的 zsh 配置锁。", "Couldn't access EnvMaster's zsh configuration lock."],
  ["无法定位 zsh 配置目录。", "Couldn't find the zsh configuration folder."],
  ["zsh 配置路径必须指向普通文件。", "The zsh configuration path must point to a regular file."],
  ["更新地址尚未配置。", "No update source is configured."],
  ["更新清单的 JSON 格式无效。", "The update manifest contains invalid JSON."],
  ["无法检查更新，请重试。", "Couldn't check for updates. Try again."],
  ["无法打开下载地址。", "Couldn't open the download page."],
  ["无法发起更新检查。", "Couldn't start the update check."],
  ["无法读取更新清单，或清单超过 64 KB。", "The update manifest couldn't be read or exceeds 64 KB."],
  ["无法连接更新服务，请检查网络或更新地址后重试。", "Couldn't connect to the update service. Check your connection or the update URL and try again."],
  ["更新地址须为不带修订号的 GitHub Gist Raw JSON 地址。", "The update URL must point to a raw GitHub Gist JSON file without a revision ID."],
  ["安装包地址须为 GitHub Releases 上与当前系统匹配的 HTTPS 下载地址。", "The installer URL must be an HTTPS download on GitHub Releases for your operating system."],
  ["更新清单的版本号无效。", "The update manifest has an invalid version number."],
  ["更新清单的最低支持版本无效。", "The update manifest has an invalid minimum supported version."],
  ["最低支持版本不能高于最新版本。", "The minimum supported version can't be newer than the latest version."],
]);

const englishPrefixes = [
  ["无法保存文件：", "Couldn't save the file: "],
  ["无法访问 EnvMaster 的变量数据：", "Couldn't access EnvMaster's variable data: "],
  ["无法访问 Windows 用户环境变量：", "Couldn't access your Windows user environment variables: "],
  ["无法启动分组终端：", "Couldn't start the group shell: "],
  ["无法访问 EnvMaster 的分组数据：", "Couldn't access EnvMaster's group data: "],
  ["无法创建分组终端启动文件：", "Couldn't create the file that launches the group in Terminal: "],
  ["无法定位 EnvMaster：", "Couldn't locate EnvMaster: "],
];

export function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function localizedError(message: string, language: Language): string {
  if (language !== "en") return message;
  const translation = englishErrors.get(message);
  if (translation) return translation;

  for (const [prefix, english] of englishPrefixes) {
    if (message.startsWith(prefix)) return english + message.slice(prefix.length);
  }

  const groupVariable = /^请编辑分组变量 (.+?) 后重试。(.+)$/s.exec(message);
  if (groupVariable) {
    const [, key, reason] = groupVariable;
    return `Edit the group variable ${key} and try again. ${englishErrors.get(reason) ?? reason}`;
  }

  const file = /^无法访问 (.+?)：(.+)$/s.exec(message);
  if (file) return `Couldn't access ${file[1]}: ${file[2]}`;

  return message;
}
