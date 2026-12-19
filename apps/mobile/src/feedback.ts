import { t } from "./i18n";
import type { IdentityStatusReport, PhoneUnwrapReport, ProjectStatus } from "./phone-identity/api";
import type { PhoneRuntimeStatus, Transport, WifiAutoListenStatus } from "./phone-identity/runtime";

export const identityLabels = {
  ready: "identityReady",
  not_configured: "identityMissing",
  deletion_pending: "identityPending",
  unavailable: "identityUnavailable",
  unsupported: "unsupported",
} as const;

export function pairedCount(identity: IdentityStatusReport | null | undefined) {
  return identity?.pairedDesktops.filter(device => !device.deletionPending).length ?? 0;
}

export function listening(wifi: WifiAutoListenStatus) {
  return wifi.enabled && wifi.state === "listening" && wifi.networkReady !== false && !wifi.errorCategory;
}

export function transportLabel(transport: Transport) {
  return transport === "qr" ? t("qrCode") : transport === "usb" ? "USB" : "Wi-Fi";
}

export function headline(
  identity: IdentityStatusReport | null | undefined,
  runtime: PhoneRuntimeStatus | null | undefined,
  platform?: ProjectStatus["platform"],
) {
  if (identity === undefined) return [t("readingIdentity"), t("pleaseWait"), "loading"];
  if (!identity) return [t("identityReadFailed"), t("recheckHint"), "quiet"];
  if (identity.state === "not_configured") return [t("createPhoneIdentity"), t("hardwareIdentity"), ""];
  if (identity.state !== "ready") return [t(identityLabels[identity.state]), t("seeSettings"), "quiet"];
  if (!pairedCount(identity)) return [t("addFirst"), t("pairHint"), ""];
  if (runtime === undefined) return [t("checkingListener"), t("stayOpen"), "loading"];
  if (!runtime) return [t("wifiUnknown"), t("automaticRetry"), "quiet"];
  const { wifi, currentRequest } = runtime;
  if (currentRequest) {
    if (currentRequest.phase === "displaying_response") return [t("showingQr"), t("scanResponse"), ""];
    if (currentRequest.phase === "sending_response") return [t("sending"), t("stayOpen"), "loading"];
    return [t("requestReceived"), t("checkSource"), ""];
  }
  if (wifi.state === "handling_request") return [t("connecting"), t("pauseCloses"), "loading"];
  if (!wifi.enabled) return [t("disabled"), t("enableHint"), "quiet"];
  if (wifi.networkReady === false) return [t("offline"), t("reconnect"), "quiet"];
  if (listening(wifi)) return [t("listening"), t("listeningHint"), ""];
  if (platform === "ios" && wifi.errorCategory === "wifi_listener_unavailable") {
    return [t("listenerFailed"), t("checkLocalNetwork"), "quiet"];
  }
  if (wifi.errorCategory) return [t("listenerFailed"), t("checkNetwork"), "quiet"];
  if (wifi.state === "waiting_for_prerequisites") return [t("prerequisites"), t("checkPairing"), "quiet"];
  return [t("restoring"), t("stayOpen"), "loading"];
}

// Only failures before a verified request need a scanner notice. Once a request
// exists, native runtime feedback owns the outcome and retry instructions.
export function scanNotice(result: PhoneUnwrapReport): "" | { scanError: "cameraDenied" | "qrFailed" } {
  if (result.requestFingerprint || result.authenticated || result.errorCategory === "user_cancelled"
    || result.errorCategory === "lifecycle_cancelled") return "";
  return { scanError: result.errorCategory === "camera_permission_denied" ? "cameraDenied" : "qrFailed" };
}

const outcomes = {
  response_sent: "sent",
  response_displayed: "displayed",
  cancelled: "cancelled",
  timed_out: "timedOut",
  send_timed_out: "sendTimedOut",
  request_expired: "requestExpired",
  connection_lost: "disconnected",
  interrupted: "interrupted",
  failed: "failed",
} as const;

export function lastRequest(status: PhoneRuntimeStatus) {
  const { lastRequest: last, wifi, currentRequest } = status;
  if (!last) return { title: t("noRequest"), hint: "" };
  const title = t(outcomes[last.outcome] ?? outcomes.failed);
  if (currentRequest || wifi.state === "handling_request") return { title, hint: "" };
  if (last.outcome === "response_sent" || last.outcome === "response_displayed") {
    return { title, hint: t("checkComputer") };
  }
  if (last.transport === "qr") return { title, hint: t("retryQr") };
  if (last.transport === "wifi") {
    if (!wifi.enabled) return { title, hint: t("retryEnableWifi") };
    if (!listening(wifi)) return { title, hint: t("retryLater") };
  }
  if (last.outcome === "connection_lost" || last.outcome === "send_timed_out") {
    return { title, hint: t(last.transport === "usb" ? "retryUsb" : "retryWifi") };
  }
  if (last.outcome === "timed_out") return { title, hint: t("retryVerification") };
  return { title, hint: t(last.outcome === "interrupted" ? "retryForeground" : "retryNow") };
}
