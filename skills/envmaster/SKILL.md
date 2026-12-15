---
name: envmaster
description: Guide users through local environment variable setup on Windows and macOS with EnvMaster. Identify variable names, choose an appropriate scope, and open the local entry window so users can enter API keys themselves. Also use to check configuration status or add known non-secret settings.
metadata:
  version: "0.3.0"
---

# EnvMaster

On Windows, use `envmaster-cli.exe` from PATH or run the CLI from the install
directory, normally `& "$env:LOCALAPPDATA\EnvMaster\envmaster-cli.exe"` in
PowerShell. On macOS, use `envmaster` from PATH or
`/Applications/EnvMaster.app/Contents/MacOS/envmaster`. Use the actual project
directory for project commands and the actual executable path for custom
installations. Run `agent --help` when checking which commands an older install
supports.

## Guide the user to the entry window

1. **Identify the variable.** Use the user's instructions or look in the
   project's example config (such as `.env.example`), docs, or source for the
   name the app reads. If the name is still unclear, ask a question the user can
   answer, such as “Which service issued your API key?” or “Which app are you
   setting up?” Use the answer to find the name. A provider's documented
   default is appropriate when the integration uses that convention. If the
   project specifies a different name, use the project's name. If it is still
   unclear, ask for the tool's setup instructions or variable name only.
2. **Choose the scope.** Use `agent current-group` to see the bound group and
   reuse it when it matches the request. On older versions, `agent check NAME`
   can establish whether there is a binding. For an unbound project, deleted
   group, or different requested environment, use `agent groups` and offer
   suitable groups by name. Confirm the choice if the request did not identify
   a group, even when only one exists, and run `agent bind GROUP_ID`. If none
   fits, suggest a name such as “My App · Local”.
   Once the user agrees, run `agent create-group "My App · Local"`, then
   `agent bind GROUP_ID` using the returned ID. For a non-Git project, bind from
   the project root. If an older EnvMaster lacks `create-group`, ask the user
   to create the group in EnvMaster and then list groups and bind it. Use
   `--global` only for explicitly requested shared settings.
3. **Open the window.** As soon as the name and scope are known, run
   `agent check NAME`. For `missing` or `empty`, run `agent prompt NAME`
   yourself so EnvMaster opens the local input window. For global variables
   use `agent check --global NAME` and `agent prompt --global NAME`. On
   `input_requested`, ask the user to enter the key and save in EnvMaster.
   If the variable is already `configured`, guide the user to edit it in
   EnvMaster if they want to replace it. If the client blocks opening desktop
   apps, use its normal approval flow when available. Otherwise, tell the user
   which scope to open in EnvMaster and which name to enter in “Add variable”.
4. **Confirm and continue.** After the user says they saved, check the same
   name and scope again. `configured` means EnvMaster saved a non-empty value.
   For local use, give the user their existing start command prefixed with
   `project-run --` using the platform's EnvMaster CLI, or tell them how to
   open the selected group from EnvMaster. Windows global variables are user
   environment variables. Open a new terminal from the Start menu to load
   changes. On macOS, global variables load in new interactive zsh sessions
   when terminal loading is enabled.

For example, “I want to test sending email locally. Open EnvMaster so I can
enter the API key” may omit the service and project group. If the project
has no mail integration clues, ask which mail service issued the key. When
the name is known, resolve the local group and open the window.

Keep credential values out of chat, command arguments, and logs. Look for
variable names in examples and code. Leave real `.env` files, process
environments, and the EnvMaster store unread. Run tests with fixtures or
non-secret configuration.

## Check or add ordinary settings

`agent check [NAME...]` returns names with `configured`, `empty`, or `missing`
status. With no names it lists saved entries. To troubleshoot inherited
global defaults, check each relevant scope separately.

Use `agent set [--global] NAME VALUE` for known non-secret values only.
Pass the name and value as separate, shell-quoted arguments. Existing
entries can be edited in EnvMaster.
