---
name: envmaster
description: Check EnvMaster global or project-group environment variables, add known non-secret configuration, and open EnvMaster for the user to enter credentials. Use for local environment setup or troubleshooting with EnvMaster.
metadata:
  version: "0.1.0"
---

# EnvMaster

Use `envmaster` from PATH or
`/Applications/EnvMaster.app/Contents/MacOS/envmaster` for a standard macOS
installation.

Choose the scope from the user's request:

- **Global** applies to EnvMaster's global variables for the current user. Use
  `envmaster agent check --global [NAME...]`,
  `envmaster agent set --global NAME VALUE`, or
  `envmaster agent prompt --global NAME`. Make global changes when the user
  requests that scope.
- **Project** applies to the group bound to the current checkout or folder.
  Run `envmaster agent check [NAME...]`, `envmaster agent set NAME VALUE`, or
  `envmaster agent prompt NAME` from the project directory. If the group is
  missing, run `envmaster agent groups`, ask which group to use if unclear,
  and bind the selected group with `envmaster agent bind GROUP_ID`.

Find required names in the user's request or project configuration, such as
`.env.example`, a schema, or source code. With no names, `check` lists the
saved entries in the chosen scope. Its JSON contains only names and
`configured`, `empty`, or `missing` statuses. A configured value is present
in EnvMaster and may still require application validation. If diagnosing a
project with global defaults, check each requested scope separately.

Use `set` for known non-secret values. Pass the name and value as separate
arguments and quote each for the shell. Existing entries can be edited in the
app. For missing or empty credentials, use `prompt` to open EnvMaster for the
user. After the user saves, rerun `check` in the same scope. Keep credentials
out of chat, commands, and logs. Leave secret files and the EnvMaster store
unread.

For work that needs real credentials, give the user the app's start command
to run locally. Global variables load in a new interactive zsh when terminal
loading is enabled. Use `envmaster project-run -- <existing start command>`
to apply group variables. Tests run by the agent should use fixtures or
non-secret configuration.
