import { t } from "./i18n";
import { CircleCheck, Cpu, Fingerprint, Globe, LifeBuoy, LockKeyhole, Monitor, ShieldCheck, Smartphone, TriangleAlert } from "lucide-react";
import { AuroraKey } from "./AuroraKey";
import { Art, Heading, Row } from "./components";
import { phone } from "./phone-identity/api";
import type { Phone } from "./phone-identity/usePhone";
import type { Navigation } from "./navigation";

export function Welcome({ nav }: { nav: Navigation }) {
  return <>
    <button className="icon languageShortcut" aria-label={t("language")} onClick={() => nav.open("language")}><Globe /></button>
    <div className="centerpiece">
      <AuroraKey />
      <h2 className="word">Lumekey</h2>
      <p>{t("tagline")}</p>
    </div>
    <button className="btn primary" onClick={() => nav.open("create")}>{t("start")}</button>
    <button className="btn plain" onClick={() => nav.open("how")}>{t("learn")}</button>
  </>;
}

export function Create({ model, nav }: { model: Phone; nav: Navigation }) {
  const backend = model.project?.platform === "ios" ? "Secure Enclave" : "StrongBox";
  const canCreate = !!model.project && model.identity?.state === "not_configured";
  function create() {
    if (!canCreate) return;
    void model.run(t("creating"), async () => {
      const result = await phone.create();
      if (result.state === "ready") {
        nav.open("created");
        return "";
      }
      return [t("createError"), result.errorCategory].filter(Boolean).join(" ");
    });
  }
  if (model.pending) return <div className="centerpiece loading"><Art icon={Cpu} /><h2>{t("creatingTitle")}</h2></div>;
  return <>
    <Heading title={t("createPhoneIdentity")} back={nav.back} />
    <Art icon={Cpu} />
    <section className="card">
      <Row icon={LockKeyhole} title={t("keysStay")} desc={t("protectedBy", { backend })} />
      <Row icon={Fingerprint} title={t("verifyEach")} desc={t("setupBiometrics")} />
      <Row icon={LifeBuoy} title={t("prepareRecovery")} desc={t("testFirst")} />
    </section>
    <div className="spacer" />
    {canCreate ? <button className="btn primary" disabled={model.busy} onClick={create}>{t("create")}</button>
      : <button className="btn primary" onClick={() => nav.reset("home")}>{t("phoneStatus")}</button>}
    <button className="btn plain" onClick={() => nav.open("recovery")}>{t("viewRecovery")}</button>
  </>;
}

export function Created({ model, nav }: { model: Phone; nav: Navigation }) {
  return <>
    <div className="centerpiece">
      <Art icon={CircleCheck} />
      <h2>{t("created")}</h2>
      <p>{t("canPair")}</p>
    </div>
    <button className="btn primary" disabled={!model.ready || model.busy} onClick={() => {
      nav.reset("home");
      nav.open("add");
    }}>{t("addComputer")}</button>
    <button className="btn plain" onClick={() => nav.reset("home")}>{t("pairLater")}</button>
  </>;
}

export function How({ nav }: { nav: Navigation }) {
  return <>
    <Heading title={t("how")} back={nav.back} />
    <Art icon={ShieldCheck} />
    <h2 className="sectionTitle">{t("youConfirm")}</h2>
    <section className="card">
      <Row icon={Smartphone} title={t("keysOnPhone")} desc={t("pairedRequest")} />
      <Row icon={Fingerprint} title={t("freshVerify")} desc={t("verifyFlow")} />
      <Row icon={Monitor} title={t("desktopDecrypt")} desc={t("oneResponse")} />
    </section>
  </>;
}

export function Recovery({ nav }: { nav: Navigation }) {
  const steps = [
    [t("includeRecovery"), t("independent")],
    [t("testRecovery"), t("testFile")],
    [t("keepOld"), t("reencrypt")],
  ];
  return <>
    <Heading title={t("recovery")} back={nav.back} />
    <Art icon={LifeBuoy} />
    <h2 className="sectionTitle">{t("beforeSwitch")}</h2>
    <section className="card">
      {steps.map(([title, desc], i) => <div className="row" key={title}>
        <span className="number">{i + 1}</span><div>{title}<small>{desc}</small></div>
      </div>)}
    </section>
    <p className="note"><TriangleAlert />{t("keepPairing")}</p>
  </>;
}
