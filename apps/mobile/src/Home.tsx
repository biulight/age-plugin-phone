import i18n, { t } from "./i18n";
import { useEffect, useState } from "react";
import { Ban, CircleCheck, Clock3, Link2Off, Monitor, ScanLine, Wifi } from "lucide-react";
import { AuroraKey } from "./AuroraKey";
import { Fingerprint, Row } from "./components";
import { headline, lastRequest, pairedCount, scanNotice, transportLabel } from "./feedback";
import { phone } from "./phone-identity/api";
import type { PhoneRuntimeStatus } from "./phone-identity/runtime";
import type { Phone } from "./phone-identity/usePhone";

function CurrentRequest({ request }: { request: NonNullable<PhoneRuntimeStatus["currentRequest"]> }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const remaining = Math.ceil((request.deadlineUnixMs - now) / 1000);
  return <section className="card pad">
    <small>{transportLabel(request.transport)} · {t("untrusted")}</small>
    <strong><bdi>{request.desktopLabel || t("unnamed")}</bdi></strong>
    {request.phase !== "displaying_response" &&
      <p>{remaining > 0
        ? t(request.phase === "sending_response" ? "sendSecondsLeft" : "verifySecondsLeft", { seconds: remaining })
        : t("waitingResult")}</p>}
    <details><summary>{t("requestFingerprint")}</summary><Fingerprint value={request.requestFingerprint} /></details>
  </section>;
}

function LastRequest({ runtime }: { runtime: PhoneRuntimeStatus }) {
  const last = runtime.lastRequest;
  const { title, hint } = lastRequest(runtime);
  const minutes = last ? Math.floor((Date.now() / 1000 - last.finishedAtUnix) / 60) : 0;
  const time = minutes < 1 ? t("justNow") : minutes < 60 ? t("minutesAgo", { minutes })
    : last && new Date(last.finishedAtUnix * 1000).toLocaleString(i18n.language, {month:"numeric",day:"numeric",hour:"numeric",minute:"2-digit"});
  const completed = last?.outcome === "response_sent" || last?.outcome === "response_displayed";
  const timeout = last?.outcome === "timed_out" || last?.outcome === "send_timed_out" || last?.outcome === "request_expired";
  const icon = !last || timeout ? Clock3 : completed ? CircleCheck
    : last.outcome === "connection_lost" ? Link2Off : Ban;
  return <>
    <h3>{t("lastRequest")}{last && ` · ${transportLabel(last.transport)}`}</h3>
    <section aria-live="polite" className={"card last " + (!last ? "" : completed ? "good" : "caution")}>
      <Row icon={icon} title={title} desc={hint} value={last && time} />
    </section>
  </>;
}

export function Home({ model, devices, settings }: { model: Phone; devices: () => void; settings: () => void }) {
  const { project, identity, runtime, busy, pending, ready, run, toggleWifi } = model;
  const count = pairedCount(identity);
  const transport = runtime?.currentRequest?.transport;
  const [title, subtitle, style] = project === null
    ? [t("serviceUnavailable"), t("recheckHint"), "quiet"]
    : headline(project && identity, runtime, project?.platform);
  function scan() {
    void run(t("scanning"), async () => scanNotice(await phone.scan()));
  }
  return <>
    <header>
      <h1 className="logoText">Lumekey</h1>
      {ready && count > 0 && <button className="icon" aria-label={t("scan")} disabled={busy} onClick={scan}><ScanLine /></button>}
    </header>
    <div className={"homehero " + style}>
      <AuroraKey />
      <div role="status"><h2>{title}</h2><p>{subtitle}</p></div>
    </div>
    {project === null || identity === null ?
      <button className="btn primary" disabled={busy} onClick={model.recheck}>{t("recheck")}</button>
      : project && identity && !ready ?
        <button className="btn primary" onClick={settings}>{identity.state === "not_configured" ? t("start") : t("identityRecovery")}</button>
      : ready && count === 0 ?
        <button className="btn primary" onClick={devices}>{t("addComputer")}</button>
      : ready && <>
        {runtime?.currentRequest && <CurrentRequest key={runtime.currentRequest.requestFingerprint} request={runtime.currentRequest} />}
        <section className="card">
          {runtime ? <Row icon={Wifi} title={t("autoListen")} action={toggleWifi}
            disabled={!!pending || (!!transport && transport !== "wifi")}
            checked={runtime.wifi.enabled} desc={transport === "wifi" && t("pauseInterrupts")} />
            : <Row icon={Wifi} title={t("autoListen")} value={runtime === null ? t("unknown") : t("checking")} />}
          <Row icon={Monitor} title={t("pairedDevices")} value={count} action={devices} />
        </section>
        {runtime && <LastRequest runtime={runtime} />}
      </>}
  </>;
}
