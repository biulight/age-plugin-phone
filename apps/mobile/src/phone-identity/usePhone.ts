import { t } from "../i18n";
import type { scanNotice } from "../feedback";
import { useCallback, useEffect, useRef, useState } from "react";
import { phone, type IdentityStatusReport, type ProjectStatus } from "./api";
import { createRuntimeReader, setWifiAutoListen, type PhoneRuntimeStatus } from "./runtime";

type Notice = string | ReturnType<typeof scanNotice>;

export function usePhone() {
  const [project, setProject] = useState<ProjectStatus | null>();
  const [identity, setIdentity] = useState<IdentityStatusReport | null>();
  const [runtime, setRuntime] = useState<PhoneRuntimeStatus | null>();
  const [pending, setPending] = useState("");
  const [notice, setNotice] = useState<Notice>("");
  const locked = useRef(false);
  const identityRead = useRef(0);
  const refreshIdentity = useCallback(async () => {
    const token = ++identityRead.current;
    const next = await phone.identity().catch(() => null);
    if (token === identityRead.current) setIdentity(next);
  }, []);

  const recheck = useCallback(() => {
    void phone.project().then(setProject, () => setProject(null));
    void refreshIdentity();
  }, [refreshIdentity]);
  useEffect(recheck, [recheck]);

  const refreshRuntime = useRef<() => Promise<void>>(async () => {});
  useEffect(() => {
    if (!project) return;
    const android = project.platform === "android";
    let disposed = false;
    let read = 0;
    const reader = createRuntimeReader(status => {
      if (!disposed) setRuntime(status);
    });
    async function refresh() {
      const revision = ++read;
      try {
        await reader.refresh();
      } catch {
        if (!disposed && read === revision) setRuntime(null);
      }
    }
    refreshRuntime.current = refresh;
    function visible() {
      if (!disposed && document.visibilityState === "visible") void refresh();
    }
    function resume() {
      visible();
      if (document.visibilityState === "visible") void refreshIdentity();
    }
    visible();
    // iOS reads the same snapshot on its foreground timer. Tauri's Swift plugin
    // registry is owned by a separate IPC queue from the network callbacks.
    const listener = android ? reader.listen(visible) : undefined;
    void listener?.then(visible, visible);
    const timer = window.setInterval(visible, android ? 5000 : 1000);
    document.addEventListener("visibilitychange", resume);
    window.addEventListener("focus", visible);
    return () => {
      disposed = true;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", resume);
      window.removeEventListener("focus", visible);
      void listener?.then(handle => handle.unregister()).catch(() => {});
    };
  }, [project, refreshIdentity]);

  const fingerprint = runtime?.currentRequest?.requestFingerprint;
  const finished = runtime?.lastRequest?.finishedAtUnix;
  useEffect(() => {
    if (fingerprint || finished != null) setNotice(previous => typeof previous === "string" ? previous : "");
  }, [fingerprint, finished]);

  const handling = runtime?.wifi.state === "handling_request" || !!runtime?.currentRequest;
  async function run(message: string, action: () => Promise<Notice>, allowPause = false) {
    if (locked.current || (handling && !allowPause)) return;
    locked.current = true;
    setNotice("");
    setPending(message);
    try {
      setNotice(await action());
    } catch {
      setNotice(t("operationFailed"));
    } finally {
      await Promise.all([refreshIdentity(), refreshRuntime.current()]);
      setPending("");
      locked.current = false;
    }
  }

  function toggleWifi() {
    if (!runtime || (runtime.currentRequest && runtime.currentRequest.transport !== "wifi")) return;
    const enabled = !runtime.wifi.enabled;
    void run(t("updating"), async () => {
      const result = await setWifiAutoListen(enabled);
      return result.enabled === enabled ? "" : t("updateFailed");
    }, !enabled);
  }

  return {
    project, identity, runtime, pending, run, toggleWifi, recheck,
    notice: typeof notice === "string" ? notice : t(notice.scanError),
    busy: handling || !!pending,
    ready: !!project && identity?.state === "ready",
    dismiss: () => setNotice(""),
  };
}

export type Phone = ReturnType<typeof usePhone>;
