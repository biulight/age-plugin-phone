import { t } from "./i18n";
import type { IdentityStatusReport } from "./phone-identity/api";
import type { PhoneRuntimeStatus, WifiAutoListenStatus } from "./phone-identity/runtime";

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

export function headline(identity: IdentityStatusReport | null | undefined, runtime: PhoneRuntimeStatus | null | undefined) {
  if (identity === undefined) return [t("readingIdentity"), t("pleaseWait"), "loading"];
  if (!identity) return [t("identityReadFailed"), t("recheckHint"), "quiet"];
  if (identity.state === "not_configured") return [t("createPhoneIdentity"), t("hardwareIdentity"), ""];
  if (identity.state !== "ready") return [t(identityLabels[identity.state]), t("seeSettings"), "quiet"];
  if (!pairedCount(identity)) return [t("addFirst"), t("pairHint"), ""];
  if (runtime === undefined) return [t("checkingListener"), t("stayOpen"), "loading"];
  if (!runtime) return [t("wifiUnknown"), t("automaticRetry"), "quiet"];
  const { wifi, currentRequest } = runtime;
  if (currentRequest) return currentRequest.phase === "sending_response"
    ? [t("sending"), t("checkComputer"), "loading"]
    : [t("requestReceived"), t("checkSource"), ""];
  if (wifi.state === "handling_request") return [t("connecting"), t("pauseCloses"), "loading"];
  if (!wifi.enabled) return [t("disabled"), t("enableHint"), "quiet"];
  if (wifi.networkReady === false) return [t("offline"), t("reconnect"), "quiet"];
  if (listening(wifi)) return [t("listening"), t("listeningHint"), ""];
  if (wifi.errorCategory) return [t("listenerFailed"), t("checkNetwork"), "quiet"];
  if (wifi.state === "waiting_for_prerequisites") return [t("prerequisites"), t("checkPairing"), "quiet"];
  return [t("restoring"), t("stayOpen"), "loading"];
}

const outcomes = {
  response_sent: "sent",
  cancelled: "cancelled",
  timed_out: "timedOut",
  connection_lost: "disconnected",
  interrupted: "interrupted",
  failed: "failed",
} as const;

export function lastRequest(status: PhoneRuntimeStatus) {
  const { lastRequest: last, wifi, currentRequest } = status;
  if (!last) return { title: t("noRequest"), hint: "" };
  const title = t(outcomes[last.outcome] ?? outcomes.failed);
  if (currentRequest || wifi.state === "handling_request") return { title, hint: "" };
  if (last.outcome === "response_sent") return { title, hint: t("checkComputer") };
  const hint = listening(wifi) ? t("retryNow") : t("retryLater");
  return { title, hint };
}
