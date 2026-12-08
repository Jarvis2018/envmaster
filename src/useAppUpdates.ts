import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { errorMessage } from "./commandErrors";

interface UpdateRelease {
  version: string;
  downloadUrl: string;
  notes: string;
  required: boolean;
}

export function useAppUpdates() {
  const [version, setVersion] = useState("");
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [checking, setChecking] = useState(true);
  const [upToDate, setUpToDate] = useState(false);
  const [checkError, setCheckError] = useState("");
  const [release, setRelease] = useState<UpdateRelease | null>(null);
  const [opening, setOpening] = useState(false);
  const [downloadOpened, setDownloadOpened] = useState(false);
  const [downloadError, setDownloadError] = useState("");

  useEffect(() => {
    let current = true;
    void getVersion().then((value) => {
      if (current) setVersion(value);
    }).catch(() => {});

    async function checkAtLaunch() {
      try {
        const source = await invoke<string | null>("app_update_source");
        if (!current) return;
        setConfigured(Boolean(source));
        if (!source) return;
        const latest = await invoke<UpdateRelease | null>("check_app_update");
        if (current && latest?.required) setRelease(latest);
      } catch (error) {
        if (current) setCheckError(errorMessage(error));
      } finally {
        if (current) setChecking(false);
      }
    }

    void checkAtLaunch();
    return () => { current = false; };
  }, []);

  async function check() {
    if (checking || !configured) return;
    setChecking(true);
    setUpToDate(false);
    setCheckError("");
    setDownloadError("");
    setDownloadOpened(false);
    try {
      const latest = await invoke<UpdateRelease | null>("check_app_update");
      if (latest) setRelease(latest);
      else setUpToDate(true);
    } catch (error) {
      setCheckError(errorMessage(error));
    } finally {
      setChecking(false);
    }
  }

  async function download() {
    if (opening || !release) return;
    setOpening(true);
    setDownloadError("");
    try {
      await invoke("open_update_download", { downloadUrl: release.downloadUrl });
      setDownloadOpened(true);
    } catch (error) {
      setDownloadError(errorMessage(error));
    } finally {
      setOpening(false);
    }
  }

  function dismiss() {
    if (release?.required) return;
    setRelease(null);
  }

  return { version, configured, checking, upToDate, checkError, release, opening, downloadOpened, downloadError, check, download, dismiss };
}
