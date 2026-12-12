import { addPluginListener, invoke } from "@tauri-apps/api/core";

export interface WifiAutoListenStatus {
  enabled: boolean;
  state: "disabled" | "waiting_for_prerequisites" | "listening" | "handling_request" | "suspended";
  networkReady?: boolean;
  errorCategory: string | null;
}

type Transport = "wifi" | "usb" | "qr";
type Outcome = "response_sent" | "cancelled" | "timed_out" | "connection_lost" | "interrupted" | "failed";

export interface PhoneRuntimeStatus {
  revision: number;
  wifi: WifiAutoListenStatus;
  currentRequest: {
    transport: Transport;
    desktopLabel: string;
    requestFingerprint: string;
    phase: "verifying" | "sending_response";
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

const outcomes: Record<Outcome, string> = {
  response_sent: "Response sent.",
  cancelled: "Request cancelled.",
  timed_out: "Request timed out.",
  connection_lost: "Connection interrupted.",
  interrupted: "Request stopped when the app left the foreground.",
  failed: "Request failed.",
};

export function lastRequestText(status: PhoneRuntimeStatus): string {
  const last = status.lastRequest;
  if (!last) return "No completed request in this session.";
  const time = new Date(last.finishedAtUnix * 1000).toLocaleTimeString();
  const label = outcomes[last.outcome] ?? "Request failed.";
  const result = `${label} ${time}`;
  if (status.currentRequest || last.outcome === "response_sent") return result;
  if (status.wifi.state === "listening") return `${result} Start a new decryption on your computer.`;
  return `${result} Once Wi-Fi is listening again, start a new decryption on your computer.`;
}
