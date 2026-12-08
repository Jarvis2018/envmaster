import { useEffect, useLayoutEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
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

type Dialog =
  | { kind: "edit"; originalKey: string | null }
  | { kind: "delete"; key: string }
  | { kind: "create-group" }
  | { kind: "rename-group"; group: Group }
  | { kind: "delete-group"; group: Group };

type GroupAction = "rename-group" | "delete-group";

function GroupMenu({ group, trigger, onClose, onAction }: {
  group: Group;
  trigger: HTMLButtonElement;
  onClose: () => void;
  onAction: (action: GroupAction) => void;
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
      aria-label={`${group.name} 的操作`}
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
      <button type="button" role="menuitem" tabIndex={-1} className="group-menu-item" onClick={() => onAction("rename-group")}>重命名</button>
      <button type="button" role="menuitem" tabIndex={-1} className="group-menu-item danger-text" onClick={() => onAction("delete-group")}>删除</button>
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

function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export default function App() {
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
  const [toast, setToast] = useState("");
  const toastTimer = useRef<number | undefined>(undefined);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const updates = useAppUpdates();

  const activeGroup = groups?.find((group) => group.id === groupId);
  const search = query.trim().toLowerCase();
  const visibleKeys = keys?.filter((key) => key.toLowerCase().includes(search)) ?? [];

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
      .then((list) => { if (current) setKeys(list); })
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

  useEffect(() => () => window.clearTimeout(toastTimer.current), []);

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
    setToast("");
    setGroupId(nextGroupId);
  }

  function flash(message: string) {
    window.clearTimeout(toastTimer.current);
    setToast(message);
    toastTimer.current = window.setTimeout(() => setToast(""), 2400);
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
      flash(enabled ? "终端加载已启用，请打开新终端窗口" : "终端加载已停用，将在新终端窗口生效");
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
      flash(forScript ? "已复制前缀，请粘贴到 package.json 的启动命令前" : "命令已复制，可粘贴到终端运行");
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
        flash("变量已删除");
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
        flash("变量已保存");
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
      edit: dialog.kind === "edit" && dialog.originalKey === null ? "添加变量" : "编辑变量",
      delete: "删除变量",
      "create-group": "新建分组",
      "rename-group": "重命名分组",
      "delete-group": "删除分组",
    }[dialog.kind];
    const deleting = dialog.kind === "delete" || dialog.kind === "delete-group";
    const editingGroup = dialog.kind === "create-group" || dialog.kind === "rename-group";
    const blankName = dialog.kind === "edit" ? !draft.key.trim() : editingGroup && !groupName.trim();

    return (
      <Modal title={title} busy={busy} onClose={closeDialog} onSubmit={submitDialog}>
        {dialog.kind === "delete" && (
          <p className="modal-hint">删除 <code>{dialog.key}</code>？变更将在新开的终端中生效。</p>
        )}
        {dialog.kind === "delete-group" && (
          <p className="modal-hint">删除「{dialog.group.name}」及其中的所有变量？</p>
        )}
        {editingGroup && (
          <label className="field">
            分组名称
            <input
              value={groupName}
              onChange={(event) => setGroupName(event.currentTarget.value)}
              placeholder="例如 本地开发"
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
              变量名
              <input
                className="mono"
                value={draft.key}
                onChange={(event) => setDraft({ ...draft, key: event.currentTarget.value })}
                placeholder="例如 API_KEY"
                spellCheck={false}
                autoComplete="off"
                autoFocus
                required
                disabled={busy}
              />
            </label>
            {editValueVisible ? (
              <label className="field">
                变量值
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
                <span>变量值</span>
                <div className="masked-field">
                  <span aria-label="值已隐藏">••••••••</span>
                  <button type="button" className="btn ghost" disabled={busy} onClick={() => setEditValueVisible(true)}>显示并编辑</button>
                </div>
              </div>
            )}
          </>
        )}
        {dialogError && <p className="feedback" role="alert">{dialogError}</p>}
        <div className="modal-actions">
          <button type="button" className="btn ghost" disabled={busy} onClick={closeDialog}>取消</button>
          <button
            type="submit"
            className={deleting ? "btn destructive" : "btn primary"}
            disabled={busy || blankName}
          >
            {deleting ? title : "保存"}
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
      <aside className="sidebar" aria-label="变量范围">
        <nav className="scope-nav" aria-label="变量分组">
          <button
            type="button"
            className={groupId === null ? "scope-button selected" : "scope-button"}
            aria-current={groupId === null ? "page" : undefined}
            disabled={busy}
            onClick={() => selectGroup(null)}
          >
            <span className="scope-icon scope-icon-globe" aria-hidden="true" />
            <span className="scope-name">全局变量</span>
          </button>
          <div className="scope-heading">
            <h2>分组</h2>
            <button
              type="button"
              className="create-group"
              aria-label="新建分组"
              title="新建分组"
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
                  aria-label={`${group.name} 的更多操作`}
                  title="更多操作"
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
            <span>{groupError}</span>
            <button type="button" className="btn ghost" disabled={busy} onClick={() => {
              setGroupError("");
              setGroupLoadAttempt((attempt) => attempt + 1);
            }}>重新读取</button>
          </div>
        )}
        <button
          type="button"
          className="scope-button settings-button"
          aria-haspopup="dialog"
          disabled={busy}
          onClick={() => {
            setGroupMenu(null);
            setRevealed(null);
            setSettingsOpen(true);
          }}
        >设置</button>
      </aside>
      <main className="content">
        <section className="content-header" aria-labelledby="main-title">
          <div className="content-heading">
            <h1 id="main-title" title={activeGroup?.name}>{activeGroup?.name ?? "全局变量"}</h1>
            <p>{activeGroup ? "从终端或项目脚本启动程序时加载这组变量。" : "为当前 macOS 用户管理默认加载的变量。"}</p>
          </div>
        </section>

        {activeGroup ? (
          <section className="integration group-integration" aria-labelledby="integration-title">
            <div className="integration-details">
              <div className="integration-heading">
                <h2 id="integration-title">分组启动</h2>
              </div>
              <p>启动时读取本组的最新变量。同名变量优先使用本组的值。</p>
            </div>
            <div className="group-actions">
              <button type="button" className="btn ghost" disabled={busy} onClick={() => copyGroupCommand(activeGroup, true)}>复制脚本前缀</button>
              <button type="button" className="btn ghost" disabled={busy} onClick={() => copyGroupCommand(activeGroup, false)}>复制终端命令</button>
              <button type="button" className="btn primary" disabled={busy} onClick={() => openTerminal(activeGroup)}>在终端打开</button>
            </div>
          </section>
        ) : (
          <section className="integration" aria-labelledby="integration-title">
            <div className="integration-details">
              <div className="integration-heading">
                <span className={integration?.enabled ? "status-dot active" : "status-dot"} aria-hidden="true" />
                <h2 id="integration-title">终端加载</h2>
                <span className="integration-state">
                  {integration ? (integration.enabled ? "已启用" : "未启用") : integrationError ? "状态不可用" : "正在读取"}
                </span>
              </div>
              <p>启用后，新开的 zsh 会读取最新保存的全局变量，EnvMaster 退出后仍有效。</p>
            </div>
            {integration && (
              <button
                type="button"
                className="btn ghost"
                disabled={busy}
                onClick={() => changeIntegration(!integration.enabled)}
              >{integration.enabled ? "停用" : "启用终端加载"}</button>
            )}
          </section>
        )}

        {!activeGroup && integrationError && (
          <div className="feedback banner" role="alert">
            <span>{integrationError}</span>
            <button type="button" className="btn ghost" disabled={busy} onClick={refresh}>重新读取</button>
          </div>
        )}

        <section className="variable-section" aria-labelledby="variable-title">
          <div className="variable-toolbar">
            <h2 id="variable-title">变量<span className="variable-count">{keys?.length ?? ""}</span></h2>
            <div className="group-actions">
              <input
                type="search"
                className="search"
                placeholder="搜索变量名"
                aria-label="搜索变量名"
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
                添加变量
              </button>
            </div>
          </div>

          {(listError || actionError) && (
            <div className="feedback banner" role="alert">
              <span>{listError || actionError}</span>
              <button type="button" className="btn ghost" disabled={busy} onClick={refresh}>重新读取</button>
            </div>
          )}

          {keys === null ? (!listError && <div className="empty" role="status">正在读取变量…</div>) : keys.length === 0 ? (
            <div className="empty"><h3>还没有变量</h3><p>点击「添加变量」填写名称和值。</p></div>
          ) : visibleKeys.length === 0 ? (
            <div className="empty"><h3>没有匹配的变量</h3></div>
          ) : (
            <ul className="var-list">
              {visibleKeys.map((key) => {
                const value = revealed?.key === key ? revealed.value : null;
                return (
                  <li className="var-row" key={key}>
                    <code className="var-key" title={key}>{key}</code>
                    <span className={value === null ? "var-value masked-value" : "var-value"}>
                      {value === null ? <span aria-label="值已隐藏">••••••••</span> : value === "" ? <span className="empty-value">空值</span> : value}
                    </span>
                    <button
                      type="button"
                      className="row-button"
                      disabled={busy}
                      onClick={() => revealVariable(key)}
                      aria-label={value === null ? `显示 ${key} 的值` : `隐藏 ${key} 的值`}
                    >{value === null ? "查看" : "隐藏"}</button>
                    <button type="button" className="row-button" disabled={busy} onClick={() => editVariable(key)} aria-label={`编辑 ${key}`}>编辑</button>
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
                      aria-label={`删除 ${key}`}
                    >删除</button>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      </main>
      {groupMenu && (
        <GroupMenu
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
        <Modal title="设置" busy={false} onClose={() => setSettingsOpen(false)}>
          <section className="integration" aria-labelledby="app-update-title">
            <div className="integration-details">
              <h3 id="app-update-title">软件更新</h3>
              <p>当前版本 {updates.version || "—"}</p>
            </div>
            <button type="button" className="btn ghost" disabled={!updates.configured || updates.checking} onClick={updates.check}>
              {updates.checking ? "正在检查…" : "检查更新"}
            </button>
          </section>
          {updates.configured === false && <p className="modal-hint">此版本尚未配置更新地址。</p>}
          {updates.status && <p className="modal-hint" role="status">{updates.status}</p>}
          {updates.checkError && <p className="feedback" role="alert">{updates.checkError}</p>}
          <div className="modal-actions">
            <button type="button" className="btn ghost" onClick={() => setSettingsOpen(false)}>关闭</button>
          </div>
        </Modal>
      )}
      {updates.release && (
        <Modal
          title={updates.release.required ? "需要更新 EnvMaster" : "发现新版本"}
          busy={updates.release.required || updates.opening}
          onClose={updates.dismiss}
        >
          <p className="modal-hint">
            {updates.version && `${updates.version} → `}{updates.release.version}
            {updates.release.required && "。请安装新版后重新打开 EnvMaster。"}
          </p>
          {updates.release.notes && <p className="update-notes">{updates.release.notes}</p>}
          {updates.downloadOpened && <p className="modal-hint" role="status">下载地址已在浏览器打开。下载完成后，退出 EnvMaster 并安装新版。</p>}
          {updates.downloadError && <p className="feedback" role="alert">{updates.downloadError}</p>}
          <div className="modal-actions">
            {!updates.release.required && (
              <button type="button" className="btn ghost" disabled={updates.opening} onClick={updates.dismiss}>稍后</button>
            )}
            <button type="button" className="btn primary" disabled={updates.opening} onClick={updates.download}>
              {updates.opening ? "正在打开…" : "下载安装包"}
            </button>
          </div>
        </Modal>
      )}
      {toast && <div className="toast" role="status">{toast}</div>}
    </div>
  );
}
