import { addPluginListener, invoke } from "@tauri-apps/api/core";

export interface WifiAutoListenStatus {
  enabled: boolean;
  state: "disabled" | "waiting_for_prerequisites" | "listening" | "handling_request" | "suspended";
  networkReady?: boolean;
  errorCategory: string | null;
}

export type Transport = "wifi" | "usb" | "qr";
type Outcome = "response_sent" | "response_displayed" | "cancelled" | "timed_out" | "send_timed_out"
  | "request_expired" | "connection_lost" | "interrupted" | "failed";

export interface PhoneRuntimeStatus {
  revision: number;
  wifi: WifiAutoListenStatus;
  currentRequest: {
    transport: Transport;
    desktopLabel: string;
    requestFingerprint: string;
    phase: "verifying" | "sending_response" | "displaying_response";
    deadlineUnixMs: number;
  } | null;
  lastRequest: {
    transport: Transport;
    outcome: Outcome;
    finishedAtUnix: number;
  } | null;
}

export function setWifiAutoListen(enabled: boolean): Promise<WifiAutoListenStatus> {
  return invoke("plugin:phone-identity|set_wifi_auto_listen", { enabled });
}

export function readWifiStatus(): Promise<WifiAutoListenStatus> {
  return invoke("plugin:phone-identity|wifi_auto_listen_status");
}

// Events carry no request data. Query again after registration or foreground recovery.
export function createRuntimeReader(render: (status: PhoneRuntimeStatus) => void) {
  let revision = -1;
  async function refresh() {
    const before = revision;
    let status: PhoneRuntimeStatus;
    try {
      status = await invoke<PhoneRuntimeStatus>("plugin:phone-identity|runtime_status");
    } catch (error) {
      if (revision !== before) return;
      throw error;
    }
    if (status.revision <= revision) return;
    revision = status.revision;
    render(status);
  }

  function listen(onChange: () => void) {
    return addPluginListener("phone-identity", "runtimeChanged", onChange);
  }

  return { refresh, listen };
}
