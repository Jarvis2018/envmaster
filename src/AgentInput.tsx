import { useEffect, useRef, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { errorMessage, localizedError } from "./commandErrors";
import { messages, preferredLanguage } from "./i18n";

interface RequestDetails {
  group: { name: string } | null;
  name: string;
}

export default function AgentInput() {
  const [language] = useState(preferredLanguage);
  const t = messages[language];
  const [request, setRequest] = useState<RequestDetails | null>(null);
  const [hasValue, setHasValue] = useState(false);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);
  const saving = useRef(false);

  useEffect(() => {
    document.documentElement.lang = language;
    let current = true;
    invoke<RequestDetails>("agent_input_details")
      .then((details) => { if (current) setRequest(details); })
      .catch((error: unknown) => { if (current) setError(errorMessage(error)); });
    return () => { current = false; };
  }, [language]);

  async function close() {
    try {
      await getCurrentWindow().close();
    } catch (error) {
      setError(errorMessage(error));
    }
  }

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const field = input.current;
    if (!field?.value || saving.current || saved) return;
    saving.current = true;
    setBusy(true);
    setError("");
    try {
      await invoke("save_agent_input", { value: field.value });
      field.value = "";
      setHasValue(false);
      setSaved(true);
      await close();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      saving.current = false;
      setBusy(false);
    }
  }

  return (
    <main className="agent-input" aria-labelledby="agent-input-title">
      <h1 id="agent-input-title">{t.requestedVariable}</h1>
      <form onSubmit={save}>
        {request && (
          <>
            <p className="agent-input-target"><code>{request.name}</code><span>{request.group?.name ?? t.global}</span></p>
            <label className="field">
              {t.variableValue}
              <textarea
                ref={input}
                className="agent-input-value"
                onChange={(event) => setHasValue(event.currentTarget.value.length > 0)}
                autoFocus
                autoComplete="off"
                autoCapitalize="off"
                spellCheck={false}
                rows={3}
                disabled={busy || saved}
                required
              />
            </label>
          </>
        )}
        {!request && !error && <p role="status">{t.loadingVariables}</p>}
        {error && <p className="feedback" role="alert">{localizedError(error, language)}</p>}
        <div className="modal-actions">
          <button type="button" className="btn ghost" disabled={busy} onClick={() => void close()}>{saved ? t.close : t.cancel}</button>
          {request && <button type="submit" className="btn primary" disabled={busy || saved || !hasValue}>{t.save}</button>}
        </div>
      </form>
    </main>
  );
}
