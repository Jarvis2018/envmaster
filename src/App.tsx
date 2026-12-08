import { useEffect, useId, useLayoutEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { languagePreferenceKey, messages, preferredLanguage, type Language, type Messages, type ToastMessage } from "./i18n";
import { errorMessage, localizedError } from "./commandErrors";
import { useAppUpdates } from "./useAppUpdates";
import "./App.css";

interface IntegrationStatus {
  enabled: boolean;
  path: string;
}

interface Variable {
  key: string;
  value: string;
}

interface Group {
  id: string;
  name: string;
}

type SkillInstallation = { client: string; directory: string } & (
  | { state: "missing" | "installed" | "update_available" | "conflict" }
  | { state: "failed"; error: string }
);

const skillPromptPreferenceKey = "envmaster.agentSkillPromptDismissed";

function skillPromptWasDismissed() {
  try {
    return window.localStorage.getItem(skillPromptPreferenceKey) === "true";
  } catch {
    return false;
  }
}

type Dialog =
  | { kind: "edit"; originalKey: string | null }
  | { kind: "delete"; key: string }
  | { kind: "create-group" }
  | { kind: "rename-group"; group: Group }
  | { kind: "delete-group"; group: Group };

type GroupAction = "rename-group" | "delete-group";

function GroupMenu({ group, trigger, onClose, onAction, t }: {
  group: Group;
  trigger: HTMLButtonElement;
  onClose: () => void;
  onAction: (action: GroupAction) => void;
  t: Messages;
}) {
  const menuRef = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);

  useLayoutEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useLayoutEffect(() => {
    const menu = menuRef.current;
    if (!menu) return;
    function positionMenu() {
      if (!menu) return;
      const anchor = trigger.getBoundingClientRect();
      const gap = 4;
      const below = anchor.bottom + gap;
      const top = below + menu.offsetHeight <= window.innerHeight - gap
        ? below
        : Math.max(gap, anchor.top - menu.offsetHeight - gap);
      menu.style.top = `${top}px`;
      menu.style.right = `${Math.max(gap, window.innerWidth - anchor.right)}px`;
    }
    function dismissOutside(event: PointerEvent) {
      const target = event.target;
      if (target instanceof Node && !menu?.contains(target) && !trigger.contains(target)) {
        onCloseRef.current();
      }
    }
    function dismissOnScroll() {
      if (menu?.contains(document.activeElement)) trigger.focus({ preventScroll: true });
      onCloseRef.current();
    }
    positionMenu();
    menu.querySelector("button")?.focus({ preventScroll: true });
    document.addEventListener("pointerdown", dismissOutside);
    window.addEventListener("scroll", dismissOnScroll, true);
    window.addEventListener("resize", positionMenu);
    return () => {
      document.removeEventListener("pointerdown", dismissOutside);
      window.removeEventListener("scroll", dismissOnScroll, true);
      window.removeEventListener("resize", positionMenu);
    };
  }, [trigger]);

  return createPortal(
    <div
      className="group-menu"
      id="group-actions-menu"
      ref={menuRef}
      role="menu"
      aria-label={t.groupActions(group.name)}
      onKeyDown={(event) => {
        if (event.key === "Escape" || event.key === "Tab") {
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
          }
          trigger.focus({ preventScroll: true });
          onClose();
          return;
        }
        const items = [...event.currentTarget.querySelectorAll("button")];
        const current = items.findIndex((item) => item === document.activeElement);
        const next = {
          ArrowDown: (current + 1) % items.length,
          ArrowUp: (current - 1 + items.length) % items.length,
          Home: 0,
          End: items.length - 1,
        }[event.key];
        if (next !== undefined) {
          event.preventDefault();
          items[next].focus({ preventScroll: true });
        }
      }}
    >
      <button type="button" role="menuitem" tabIndex={-1} className="group-menu-item" onClick={() => onAction("rename-group")}>{t.rename}</button>
      <button type="button" role="menuitem" tabIndex={-1} className="group-menu-item danger-text" onClick={() => onAction("delete-group")}>{t.delete}</button>
    </div>,
    document.body,
  );
}

function Modal({ title, busy, onClose, onSubmit, children }: {
  title: string;
  busy: boolean;
  onClose: () => void;
  onSubmit?: (event: FormEvent<HTMLFormElement>) => void;
  children: ReactNode;
}) {
  const element = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const modal = element.current;
    modal?.showModal();
    return () => modal?.close();
  }, []);

  return (
    <dialog
      ref={element}
      className="modal"
      aria-labelledby="dialog-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onClose();
      }}
    >
      {onSubmit ? (
        <form onSubmit={onSubmit}>
          <h2 id="dialog-title">{title}</h2>
          {children}
        </form>
      ) : (
        <div className="modal-content">
          <h2 id="dialog-title">{title}</h2>
          {children}
        </div>
      )}
    </dialog>
  );
}

function LaunchButton({ label, hint, primary = false, disabled, onClick }: {
  label: string;
  hint: string;
  primary?: boolean;
  disabled: boolean;
  onClick: () => void;
}) {
  const hintId = useId();
  const [dismissed, setDismissed] = useState(false);

  useEffect(() => {
    function dismissOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") setDismissed(true);
    }
    window.addEventListener("keydown", dismissOnEscape);
    return () => window.removeEventListener("keydown", dismissOnEscape);
  }, []);

  return (
    <span className="tooltip-anchor" onMouseEnter={() => setDismissed(false)} onFocus={() => setDismissed(false)}>
      <button
        type="button"
        className={primary ? "btn primary" : "btn ghost"}
        aria-describedby={hintId}
        disabled={disabled}
        onClick={() => {
          setDismissed(true);
          onClick();
        }}
      >
        {label}
      </button>
      <span className="tooltip" id={hintId} role="tooltip" data-dismissed={dismissed}>{hint}</span>
    </span>
  );
}

export default function App() {
  const [language, setLanguage] = useState(preferredLanguage);
  const t = messages[language];
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [groupId, setGroupId] = useState<string | null>(null);
  const [groupError, setGroupError] = useState("");
  const [groupLoadAttempt, setGroupLoadAttempt] = useState(0);
  const [keys, setKeys] = useState<string[] | null>(null);
  const [integration, setIntegration] = useState<IntegrationStatus | null>(null);
  const [listError, setListError] = useState("");
  const [integrationError, setIntegrationError] = useState("");
  const [actionError, setActionError] = useState("");
  const [dialogError, setDialogError] = useState("");
  const [loadAttempt, setLoadAttempt] = useState(0);
  const [query, setQuery] = useState("");
  const [revealed, setRevealed] = useState<Variable | null>(null);
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [groupMenu, setGroupMenu] = useState<{ group: Group; trigger: HTMLButtonElement } | null>(null);
  const [groupName, setGroupName] = useState("");
  const [draft, setDraft] = useState<Variable>({ key: "", value: "" });
  const [editValueVisible, setEditValueVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const inFlight = useRef(false);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const toastTimer = useRef<number | undefined>(undefined);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [agentSkills, setAgentSkills] = useState<SkillInstallation[] | null>(null);
  const [agentSkillError, setAgentSkillError] = useState("");
  const [installingSkill, setInstallingSkill] = useState(false);
  const skillInstallAttempt = useRef(0);
  const [skillPromptDismissed, setSkillPromptDismissed] = useState(skillPromptWasDismissed);
  const [skillPromptCopied, setSkillPromptCopied] = useState(false);
  const updates = useAppUpdates();

  const activeGroup = groups?.find((group) => group.id === groupId);
  const hasInstalledSkill = agentSkills?.some(({ state }) => state === "installed");
  const hasSkillUpdate = agentSkills?.some(({ state }) => state === "update_available");
  const canInstallSkill = hasSkillUpdate || agentSkills?.some(({ state }) => state === "missing" || state === "failed");
  const showSkillPrompt = !skillPromptDismissed && !hasInstalledSkill
    && agentSkills?.some(({ state }) => state === "missing");
  const search = query.trim().toLowerCase();
  const visibleKeys = keys?.filter((key) => key.toLowerCase().includes(search)) ?? [];

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  function changeLanguage(next: Language) {
    setLanguage(next);
    try {
      window.localStorage.setItem(languagePreferenceKey, next);
    } catch {
      // The selected language is still available for this session.
    }
  }

  useEffect(() => {
    let current = true;
    invoke<Group[]>("list_groups")
      .then((list) => { if (current) setGroups(list); })
      .catch((error: unknown) => { if (current) setGroupError(errorMessage(error)); });
    return () => { current = false; };
  }, [groupLoadAttempt]);

  useEffect(() => {
    let current = true;
    const result = groupId === null
      ? invoke<string[]>("list_user_env")
      : invoke<string[]>("list_group_env", { groupId });
    result
      .then((list) => {
        if (!current) return;
        setKeys(list);
        setListError("");
      })
      .catch((error: unknown) => { if (current) setListError(errorMessage(error)); });
    return () => { current = false; };
  }, [groupId, loadAttempt]);

  useEffect(() => {
    let current = true;
    invoke<IntegrationStatus>("zsh_integration_status")
      .then((status) => { if (current) setIntegration(status); })
      .catch((error: unknown) => { if (current) setIntegrationError(errorMessage(error)); });
    return () => { current = false; };
  }, [loadAttempt]);

  useEffect(() => {
    let current = true;
    const attempt = skillInstallAttempt.current;
    invoke<SkillInstallation[]>("agent_skill_status")
      .then((status) => {
        if (!current || skillInstallAttempt.current !== attempt) return;
        setAgentSkills(status);
        setAgentSkillError("");
      })
      .catch((error: unknown) => {
        if (current && skillInstallAttempt.current === attempt) setAgentSkillError(errorMessage(error));
      });
    return () => { current = false; };
  }, [settingsOpen, loadAttempt]);

  useEffect(() => () => window.clearTimeout(toastTimer.current), []);

  useEffect(() => {
    function refreshOnFocus() {
      if (inFlight.current) return;
      setRevealed(null);
      setLoadAttempt((attempt) => attempt + 1);
    }
    window.addEventListener("focus", refreshOnFocus);
    return () => window.removeEventListener("focus", refreshOnFocus);
  }, []);

  function refresh() {
    setKeys(null);
    setIntegration(null);
    setListError("");
    setIntegrationError("");
    setActionError("");
    setRevealed(null);
    setLoadAttempt((attempt) => attempt + 1);
  }

  function selectGroup(nextGroupId: string | null) {
    setGroupMenu(null);
    if (nextGroupId === groupId) return;
    setKeys(null);
    setListError("");
    setActionError("");
    setQuery("");
    setRevealed(null);
    setToast(null);
    setGroupId(nextGroupId);
  }

  function flash(message: ToastMessage) {
    window.clearTimeout(toastTimer.current);
    setToast(message);
    toastTimer.current = window.setTimeout(() => setToast(null), 2400);
  }

  async function run(operation: () => Promise<void>, reportError = setActionError) {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    reportError("");
    try {
      await operation();
    } catch (error) {
      reportError(errorMessage(error));
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  }

  function dismissSkillPrompt() {
    setSkillPromptDismissed(true);
    try {
      window.localStorage.setItem(skillPromptPreferenceKey, "true");
    } catch {
      // Keep the prompt dismissed for this session.
    }
  }

  function openSettings() {
    setGroupMenu(null);
    setRevealed(null);
    setSkillPromptCopied(false);
    setSettingsOpen(true);
  }

  function installSkill() {
    void run(async () => {
      skillInstallAttempt.current += 1;
      setInstallingSkill(true);
      try {
        const status = await invoke<SkillInstallation[]>("install_agent_skill");
        setAgentSkills(status);
        if (status.some(({ state }) => state === "installed")) dismissSkillPrompt();
      } finally {
        setInstallingSkill(false);
      }
    }, setAgentSkillError);
  }

  function copySkillPrompt() {
    void run(async () => {
      await invoke("copy_text", { text: t.agentSkillExample });
      setSkillPromptCopied(true);
    }, setAgentSkillError);
  }

  function closeDialog() {
    setDialog(null);
    setGroupName("");
    setDraft({ key: "", value: "" });
    setEditValueVisible(false);
    setDialogError("");
  }

  function addVariable() {
    setRevealed(null);
    setActionError("");
    setDialogError("");
    setDraft({ key: "", value: "" });
    setEditValueVisible(true);
    setDialog({ kind: "edit", originalKey: null });
  }

  function editVariable(key: string) {
    setRevealed(null);
    void run(async () => {
      const value = await readValue(key);
      setDialogError("");
      setDraft({ key, value });
      setEditValueVisible(false);
      setDialog({ kind: "edit", originalKey: key });
    });
  }

  function revealVariable(key: string) {
    if (revealed?.key === key) {
      setRevealed(null);
      return;
    }
    setRevealed(null);
    void run(async () => {
      const value = await readValue(key);
      setRevealed({ key, value });
    });
  }

  function changeIntegration(enabled: boolean) {
    void run(async () => {
      setIntegration(await invoke<IntegrationStatus>("set_zsh_integration", { enabled }));
      flash(enabled ? "terminalLoadingEnabled" : "terminalLoadingDisabled");
    }, setIntegrationError);
  }

  function readValue(key: string) {
    return groupId === null
      ? invoke<string>("get_user_env", { key })
      : invoke<string>("get_group_env", { groupId, key });
  }

  function openGroupDialog(next: Extract<Dialog, { kind: "create-group" | "rename-group" | "delete-group" }>) {
    setGroupMenu(null);
    setRevealed(null);
    setActionError("");
    setDialogError("");
    setGroupName(next.kind === "rename-group" ? next.group.name : "");
    setDialog(next);
  }

  function openTerminal(group: Group) {
    void run(async () => {
      await invoke("open_group_terminal", { groupId: group.id });
    });
  }

  function copyGroupCommand(group: Group, forScript: boolean) {
    void run(async () => {
      const text = await invoke<string>("group_terminal_command", { groupId: group.id, forScript });
      await invoke("copy_text", { text });
      flash(forScript ? "scriptCopied" : "terminalCopied");
    });
  }

  function submitDialog(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!dialog) return;

    if (dialog.kind === "delete") {
      void run(async () => {
        const args = { key: dialog.key };
        const updated = groupId === null
          ? await invoke<string[]>("delete_user_env", args)
          : await invoke<string[]>("delete_group_env", { ...args, groupId });
        setKeys(updated);
        closeDialog();
        flash("variableDeleted");
      }, setDialogError);
      return;
    }

    if (dialog.kind === "edit") {
      const key = draft.key.trim();
      if (!key) return;
      void run(async () => {
        const args = { originalKey: dialog.originalKey, key, value: draft.value };
        const updated = groupId === null
          ? await invoke<string[]>("set_user_env", args)
          : await invoke<string[]>("set_group_env", { ...args, groupId });
        setKeys(updated);
        if (!key.toLowerCase().includes(search)) setQuery("");
        closeDialog();
        flash("variableSaved");
      }, setDialogError);
      return;
    }

    if (dialog.kind === "delete-group") {
      void run(async () => {
        await invoke("delete_group", { groupId: dialog.group.id });
        setGroups((list) => list?.filter((group) => group.id !== dialog.group.id) ?? []);
        if (dialog.group.id === groupId) selectGroup(null);
        closeDialog();
      }, setDialogError);
      return;
    }

    const name = groupName.trim();
    if (!name) return;
    void run(async () => {
      if (dialog.kind === "create-group") {
        const group = await invoke<Group>("create_group", { name });
        setGroups((list) => [...(list ?? []), group]);
        selectGroup(group.id);
      } else {
        const updated = await invoke<Group>("rename_group", { groupId: dialog.group.id, name });
        setGroups((list) => list?.map((group) => group.id === updated.id ? updated : group) ?? []);
      }
      closeDialog();
    }, setDialogError);
  }

  function renderDialog() {
    if (!dialog) return null;
    const title = {
      edit: dialog.kind === "edit" && dialog.originalKey === null ? t.addVariable : t.editVariable,
      delete: t.deleteVariable,
      "create-group": t.createGroup,
      "rename-group": t.renameGroup,
      "delete-group": t.deleteGroup,
    }[dialog.kind];
    const deleting = dialog.kind === "delete" || dialog.kind === "delete-group";
    const editingGroup = dialog.kind === "create-group" || dialog.kind === "rename-group";
    const blankName = dialog.kind === "edit" ? !draft.key.trim() : editingGroup && !groupName.trim();

    return (
      <Modal title={title} busy={busy} onClose={closeDialog} onSubmit={submitDialog}>
        {dialog.kind === "delete" && (
          <p className="modal-hint">{t.deleteVariablePrompt(dialog.key)}</p>
        )}
        {dialog.kind === "delete-group" && (
          <p className="modal-hint">{t.deleteGroupPrompt(dialog.group.name)}</p>
        )}
        {editingGroup && (
          <label className="field">
            {t.groupName}
            <input
              value={groupName}
              onChange={(event) => setGroupName(event.currentTarget.value)}
              placeholder={t.groupNameExample}
              autoComplete="off"
              autoFocus
              required
              disabled={busy}
            />
          </label>
        )}
        {dialog.kind === "edit" && (
          <>
            <label className="field">
              {t.variableName}
              <input
                className="mono"
                value={draft.key}
                onChange={(event) => setDraft({ ...draft, key: event.currentTarget.value })}
                placeholder={t.variableNameExample}
                spellCheck={false}
                autoComplete="off"
                autoFocus
                required
                disabled={busy}
              />
            </label>
            {editValueVisible ? (
              <label className="field">
                {t.variableValue}
                <textarea
                  value={draft.value}
                  onChange={(event) => setDraft({ ...draft, value: event.currentTarget.value })}
                  rows={4}
                  spellCheck={false}
                  autoComplete="off"
                  disabled={busy}
                />
              </label>
            ) : (
              <div className="field">
                <span>{t.variableValue}</span>
                <div className="masked-field">
                  <span aria-label={t.hiddenValue}>••••••••</span>
                  <button type="button" className="btn ghost" disabled={busy} onClick={() => setEditValueVisible(true)}>{t.showAndEdit}</button>
                </div>
              </div>
            )}
          </>
        )}
        {dialogError && <p className="feedback" role="alert">{localizedError(dialogError, language)}</p>}
        <div className="modal-actions">
          <button type="button" className="btn ghost" disabled={busy} onClick={closeDialog}>{t.cancel}</button>
          <button
            type="submit"
            className={deleting ? "btn destructive" : "btn primary"}
            disabled={busy || blankName}
          >
            {deleting ? title : t.save}
          </button>
        </div>
      </Modal>
    );
  }

  return (
    <div className="app">
      <header className="titlebar">
        <div className="window-drag-region" data-tauri-drag-region="" aria-hidden="true" />
        <img className="logo-mark" src="/logo.svg" width="18" height="18" alt="" draggable={false} />
        <span>EnvMaster</span>
      </header>
      <aside className="sidebar" aria-label={t.scope}>
        <nav className="scope-nav" aria-label={t.scopeNav}>
          <button
            type="button"
            className={groupId === null ? "scope-button selected" : "scope-button"}
            aria-current={groupId === null ? "page" : undefined}
            disabled={busy}
            onClick={() => selectGroup(null)}
          >
            <span className="scope-icon scope-icon-globe" aria-hidden="true" />
            <span className="scope-name">{t.global}</span>
          </button>
          <div className="scope-heading">
            <h2>{t.groups}</h2>
            <button
              type="button"
              className="create-group"
              aria-label={t.createGroup}
              title={t.createGroup}
              disabled={busy || groups === null}
              onClick={() => openGroupDialog({ kind: "create-group" })}
            >+</button>
          </div>
          <ul className="scope-list">
            {groups?.map((group) => (
              <li key={group.id} className={groupId === group.id ? "group-list-item selected" : "group-list-item"}>
                <button
                  type="button"
                  className="scope-button"
                  aria-current={groupId === group.id ? "page" : undefined}
                  disabled={busy}
                  onClick={() => selectGroup(group.id)}
                  title={group.name}
                >
                  <span className="scope-icon scope-icon-folder" aria-hidden="true" />
                  <span className="scope-name">{group.name}</span>
                </button>
                <button
                  type="button"
                  className="group-menu-trigger"
                  aria-label={t.moreGroupActions(group.name)}
                  title={t.moreActions}
                  aria-haspopup="menu"
                  aria-expanded={groupMenu?.group.id === group.id}
                  aria-controls={groupMenu?.group.id === group.id ? "group-actions-menu" : undefined}
                  disabled={busy}
                  onClick={(event) => {
                    setGroupMenu(groupMenu?.group.id === group.id ? null : { group, trigger: event.currentTarget });
                  }}
                  onKeyDown={(event) => {
                    if (event.key !== "ArrowDown") return;
                    event.preventDefault();
                    setGroupMenu({ group, trigger: event.currentTarget });
                  }}
                ><span aria-hidden="true">⋯</span></button>
              </li>
            ))}
          </ul>
        </nav>
        {groupError && (
          <div className="feedback sidebar-feedback" role="alert">
            <span>{localizedError(groupError, language)}</span>
            <button type="button" className="btn ghost" disabled={busy} onClick={() => {
              setGroupError("");
              setGroupLoadAttempt((attempt) => attempt + 1);
            }}>{t.retry}</button>
          </div>
        )}
        <button
          type="button"
          className="scope-button settings-button"
          aria-haspopup="dialog"
          disabled={busy}
          onClick={openSettings}
        >{t.settings}</button>
      </aside>
      <main className="content">
        <section className="content-header" aria-labelledby="main-title">
          <div className="content-heading">
            <h1 id="main-title" title={activeGroup?.name}>{activeGroup?.name ?? t.global}</h1>
            <p>{activeGroup ? t.groupDescription : t.globalDescription}</p>
          </div>
        </section>

        {activeGroup ? (
          <section className="integration group-integration" aria-labelledby="integration-title">
            <div className="integration-details">
              <div className="integration-heading">
                <h2 id="integration-title">{t.groupLaunch}</h2>
              </div>
              <p>{t.groupLaunchDescription}</p>
            </div>
            <div className="group-actions group-launch-actions">
              <LaunchButton label={t.copyScript} hint={t.copyScriptHint} disabled={busy} onClick={() => copyGroupCommand(activeGroup, true)} />
              <LaunchButton label={t.copyTerminal} hint={t.copyTerminalHint} disabled={busy} onClick={() => copyGroupCommand(activeGroup, false)} />
              <LaunchButton label={t.openTerminal} hint={t.openTerminalHint} primary disabled={busy} onClick={() => openTerminal(activeGroup)} />
            </div>
          </section>
        ) : (
          <section className="integration" aria-labelledby="integration-title">
            <div className="integration-details">
              <div className="integration-heading">
                <span className={integration?.enabled ? "status-dot active" : "status-dot"} aria-hidden="true" />
                <h2 id="integration-title">{t.terminalLoading}</h2>
                <span className="integration-state">
                  {integration ? (integration.enabled ? t.enabled : t.disabled) : integrationError ? t.statusUnavailable : t.readingStatus}
                </span>
              </div>
              <p>{t.terminalLoadingDescription}</p>
            </div>
            {integration && (
              <button
                type="button"
                className="btn ghost"
                disabled={busy}
                onClick={() => changeIntegration(!integration.enabled)}
              >{integration.enabled ? t.disable : t.enableTerminalLoading}</button>
            )}
          </section>
        )}

        {showSkillPrompt && (
          <section className="integration skill-prompt" aria-labelledby="skill-prompt-title">
            <div className="integration-details">
              <div className="integration-heading">
                <h2 id="skill-prompt-title">{t.agentSkillPromptTitle}</h2>
              </div>
              <p>{t.agentSkillPromptDescription}</p>
            </div>
            <div className="group-actions">
              <button type="button" className="btn" disabled={busy} onClick={dismissSkillPrompt}>{t.later}</button>
              <button type="button" className="btn ghost" aria-haspopup="dialog" disabled={busy} onClick={() => {
                dismissSkillPrompt();
                openSettings();
              }}>{t.agentSkillGoToSettings}</button>
            </div>
          </section>
        )}

        {!activeGroup && integrationError && (
          <div className="feedback banner" role="alert">
            <span>{localizedError(integrationError, language)}</span>
            <button type="button" className="btn ghost" disabled={busy} onClick={refresh}>{t.retry}</button>
          </div>
        )}

        <section className="variable-section" aria-labelledby="variable-title">
          <div className="variable-toolbar">
            <h2 id="variable-title">{t.variables}<span className="variable-count">{keys?.length ?? ""}</span></h2>
            <div className="group-actions">
              <input
                type="search"
                className="search"
                placeholder={t.search}
                aria-label={t.search}
                autoComplete="off"
                spellCheck={false}
                value={query}
                onChange={(event) => {
                  setRevealed(null);
                  setQuery(event.currentTarget.value);
                }}
                disabled={busy || !keys?.length}
              />
              <button type="button" className="btn primary" onClick={addVariable} disabled={busy || keys === null}>
                <span className="add-icon" aria-hidden="true">+</span>
                {t.addVariable}
              </button>
            </div>
          </div>

          {(listError || actionError) && (
            <div className="feedback banner" role="alert">
              <span>{localizedError(listError || actionError, language)}</span>
              <button type="button" className="btn ghost" disabled={busy} onClick={refresh}>{t.retry}</button>
            </div>
          )}

          {keys === null ? (!listError && <div className="empty" role="status">{t.loadingVariables}</div>) : keys.length === 0 ? (
            <div className="empty"><h3>{t.noVariables}</h3><p>{t.noVariablesHint}</p></div>
          ) : visibleKeys.length === 0 ? (
            <div className="empty"><h3>{t.noMatches}</h3></div>
          ) : (
            <ul className="var-list">
              {visibleKeys.map((key) => {
                const value = revealed?.key === key ? revealed.value : null;
                return (
                  <li className="var-row" key={key}>
                    <code className="var-key" title={key}>{key}</code>
                    <span className={value === null ? "var-value masked-value" : "var-value"}>
                      {value === null ? <span aria-label={t.hiddenValue}>••••••••</span> : value === "" ? <span className="empty-value">{t.emptyValue}</span> : value}
                    </span>
                    <button
                      type="button"
                      className="row-button"
                      disabled={busy}
                      onClick={() => revealVariable(key)}
                      aria-label={value === null ? t.showNamedValue(key) : t.hideNamedValue(key)}
                    >{value === null ? t.showValue : t.hideValue}</button>
                    <button type="button" className="row-button" disabled={busy} onClick={() => editVariable(key)} aria-label={t.editNamedVariable(key)}>{t.edit}</button>
                    <button
                      type="button"
                      className="row-button danger-text"
                      disabled={busy}
                      onClick={() => {
                        setRevealed(null);
                        setActionError("");
                        setDialogError("");
                        setDialog({ kind: "delete", key });
                      }}
                      aria-label={t.deleteNamedVariable(key)}
                    >{t.delete}</button>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      </main>
      {groupMenu && (
        <GroupMenu
          t={t}
          group={groupMenu.group}
          trigger={groupMenu.trigger}
          onClose={() => setGroupMenu(null)}
          onAction={(kind) => {
            groupMenu.trigger.focus({ preventScroll: true });
            openGroupDialog({ kind, group: groupMenu.group });
          }}
        />
      )}
      {!updates.release && renderDialog()}
      {settingsOpen && !updates.release && (
        <Modal title={t.settings} busy={busy} onClose={() => setSettingsOpen(false)}>
          <label className="integration language-setting">
            <span>{t.language}</span>
            <select value={language} onChange={(event) => changeLanguage(event.currentTarget.value === "en" ? "en" : "zh-CN")}>
              <option value="zh-CN" lang="zh-CN">简体中文</option>
              <option value="en" lang="en">English</option>
            </select>
          </label>
          <section className="integration skill-settings" aria-labelledby="agent-skill-title">
            <div className="integration-details">
              <h3 id="agent-skill-title">{t.agentSkillTitle}</h3>
              <p>{t.agentSkillDescription}</p>
            </div>
            {agentSkills && (
              <ul className="skill-destinations" aria-live="polite">
                {agentSkills.map((skill) => (
                  <li key={skill.client}>
                    <div className="skill-destination">
                      <div><strong>{skill.client}</strong><code>{skill.directory}</code></div>
                      <span data-state={skill.state}>{t.agentSkillStates[skill.state]}</span>
                    </div>
                    {skill.state === "failed" && <p className="feedback" role="alert">{skill.error}</p>}
                  </li>
                ))}
              </ul>
            )}
            {agentSkillError && <p className="feedback" role="alert">{localizedError(agentSkillError, language)}</p>}
            <div className="skill-actions">
              {hasInstalledSkill && (
                <button type="button" className="btn ghost" disabled={busy} onClick={copySkillPrompt}>{t.agentSkillCopyPrompt}</button>
              )}
              {(canInstallSkill || (!agentSkills && agentSkillError)) && (
                <button type="button" className="btn primary" disabled={busy} onClick={installSkill}>
                  {installingSkill ? t.agentSkillInstalling : hasSkillUpdate ? t.agentSkillUpdate : t.agentSkillInstall}
                </button>
              )}
            </div>
            {!agentSkills && !agentSkillError && <p className="modal-hint" role="status">{t.readingStatus}</p>}
            {skillPromptCopied && <p className="modal-hint" role="status">{t.agentSkillPromptCopied}</p>}
          </section>
          <section className="integration" aria-labelledby="app-update-title">
            <div className="integration-details">
              <h3 id="app-update-title">{t.updates}</h3>
              <p>{t.currentVersion(updates.version || "—")}</p>
            </div>
            <button type="button" className="btn ghost" disabled={!updates.configured || updates.checking} onClick={updates.check}>
              {updates.checking ? t.checking : t.checkForUpdates}
            </button>
          </section>
          {updates.configured === false && <p className="modal-hint">{t.updatesNotConfigured}</p>}
          {updates.upToDate && <p className="modal-hint" role="status">{t.upToDate}</p>}
          {updates.checkError && <p className="feedback" role="alert">{localizedError(updates.checkError, language)}</p>}
          <div className="modal-actions">
            <button type="button" className="btn ghost" disabled={busy} onClick={() => setSettingsOpen(false)}>{t.close}</button>
          </div>
        </Modal>
      )}
      {updates.release && (
        <Modal
          title={updates.release.required ? t.updateRequired : t.updateAvailable}
          busy={updates.release.required || updates.opening}
          onClose={updates.dismiss}
        >
          <p className="modal-hint">
            {updates.version && `${updates.version} → `}{updates.release.version}
          </p>
          {updates.release.required && <p className="modal-hint">{t.updateRequiredHint}</p>}
          {updates.release.notes && <p className="update-notes">{updates.release.notes}</p>}
          {updates.downloadOpened && <p className="modal-hint" role="status">{t.downloadOpened}</p>}
          {updates.downloadError && <p className="feedback" role="alert">{localizedError(updates.downloadError, language)}</p>}
          <div className="modal-actions">
            {!updates.release.required && (
              <button type="button" className="btn ghost" disabled={updates.opening} onClick={updates.dismiss}>{t.later}</button>
            )}
            <button type="button" className="btn primary" disabled={updates.opening} onClick={updates.download}>
              {updates.opening ? t.opening : t.download}
            </button>
          </div>
        </Modal>
      )}
      {toast && <div className="toast" role="status">{t[toast]}</div>}
    </div>
  );
}
