import { t, type Message } from "./i18n";
import { useRef, useState } from "react";
import { CircleCheck, Laptop, QrCode, Usb, Wifi } from "lucide-react";
import { Art, Fingerprint, Heading, Row } from "./components";
import { phone, type PairMethod, type PairTheme, type PhonePairingReport } from "./phone-identity/api";
import type { Phone } from "./phone-identity/usePhone";
import { useAndroidBack, type Navigation } from "./navigation";

const routes = {
  pair_phone_wifi: { icon: Wifi, title: "pairWifi", transport: "wifi",
    hint: "phoneFirst", step: "wifiSteps" },
  pair_phone_usb: { icon: Usb, title: "pairUsb", transport: "adb",
    hint: "commandFirst", step: "usbSteps" },
  pair_phone: { icon: QrCode, title: "pairQr", transport: "qr",
    hint: "scanDesktop", step: "qrSteps" },
} as const;

export function AddDevice({ model, nav }: { model: Phone; nav: Navigation }) {
  const methods: PairMethod[] = model.project?.platform === "android"
    ? ["pair_phone_wifi", "pair_phone_usb", "pair_phone"] : ["pair_phone_wifi", "pair_phone"];
  return <>
    <Heading title={t("addComputer")} back={nav.back} />
    <p>{t("chooseRoute")}</p>
    {methods.map(method => {
      const route = routes[method];
      return <section className="card pick" key={method}>
        <Row icon={route.icon} title={t(route.title)} desc={t(route.hint)}
          disabled={!model.ready || model.busy} action={() => nav.open({ pair: method })} />
      </section>;
    })}
    <Art icon={Laptop} />
  </>;
}

export function pairingFailureKey(category: string | null): Message {
  switch (category) {
    case "user_cancelled": return "pairCancelled";
    case "lifecycle_cancelled": case "left_foreground": return "pairBackground";
    case "scan_timeout": case "qr_timeout": case "timeout":
    case "pairing_timeout": case "confirmation_timeout": case "expired": return "pairTimeout";
    case "usb_transport_failed": return "usbFailed";
    case "wifi_transport_failure": case "wifi_transport_failed": return "wifiFailed";
    case "camera_permission_denied": return "cameraDenied";
    case "already_paired": return "alreadyPaired";
    case "operation_active": case "pairing_active": return "busy";
    default: return "pairFailed";
  }
}

export function Pairing({ method, theme, model, nav }: { method: PairMethod; theme: PairTheme; model: Phone; nav: Navigation }) {
  const route = routes[method];
  const wifi = method === "pair_phone_wifi";
  const qr = method === "pair_phone";
  const active = useRef<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [message, setMessage] = useState<Message>();
  const [saved, setSaved] = useState<PhonePairingReport>();
  function start() {
    if (active.current || !model.ready) return;
    void model.run(t("pairing"), async () => {
      const id = crypto.getRandomValues(new Uint32Array(4)).join("-");
      active.current = id;
      setWaiting(true);
      setCancelling(false);
      setMessage(undefined);
      try {
        const result = await phone.pair(method, id, theme);
        if (result.paired) setSaved(result);
        else setMessage(pairingFailureKey(result.errorCategory));
      } finally {
        active.current = null;
        setWaiting(false);
      }
      return "";
    });
  }
  async function cancel() {
    const id = active.current;
    if (!id || cancelling || qr) return;
    setCancelling(true);
    const accepted = await phone.cancelPairing(id).catch(() => false);
    // Only the original pairing invocation settles the UI. A late cancel reply
    // must not dismiss a new attempt or override a native confirmation.
    if (!accepted && active.current === id) {
      setCancelling(false);
      setMessage("cancelPending");
    }
  }
  useAndroidBack(model.project?.platform === "android" && waiting && !qr, cancel);
  if (saved) {
    const device = model.identity?.pairedDesktops.find(d => d.transcriptFingerprint === saved.transcriptFingerprint);
    return <>
      <div className="centerpiece">
        <Art icon={CircleCheck} />
        <h2>{t("saved")}</h2>
        <p>{t("finishDesktop")}</p>
        {saved.transcriptFingerprint && <Fingerprint value={saved.transcriptFingerprint} />}
      </div>
      {device && <button className="btn plain" onClick={() => {
        nav.reset("devices");
        nav.open({ detail: device.handle });
      }}>{t("viewDetails")}</button>}
      <button className="btn primary" onClick={() => nav.reset("home")}>{t("goHome")}</button>
    </>;
  }
  return <>
    <Heading title={t(route.title)} back={waiting ? undefined : nav.back} />
    <div className={waiting ? "summary loading" : "summary"}>
      <Art icon={route.icon} />
      <h2>{waiting ? (wifi ? t("waitComputer") : qr ? t("scanPhone") : t("connectingComputer")) :
        (wifi ? t("phoneFirst") : t("computerFirst"))}</h2>
      <p>{waiting && wifi ? t("runNow") : t(route.step)}</p>
    </div>
    <section className="card pad">
      <strong>{t("runOnComputer")}</strong>
      <code>age-plugin-phone setup --label "My PC" --transport {route.transport}</code>
      <small>{t("labelHelp")}</small>
    </section>
    <p>{t("compareAll")}</p>
    {message && <p className="noticeText" role="status">{t(message)}</p>}
    <div className="spacer" />
    {waiting ? !qr && <button className="btn soft" disabled={cancelling} onClick={cancel}>{cancelling ? t("cancelling") : t("cancelPairing")}</button>
      : <button className="btn primary" disabled={!model.ready || model.busy} onClick={start}>
        {message ? t("pairAgain") : wifi ? t("startWaiting") : qr ? t("scanCode") : t("connect")}
      </button>}
  </>;
}
