import type { LanguageSettings } from "./useLanguage";
import { t, type Message, type Preference } from "./i18n";
import { useState } from "react";
import { AtSign, BookOpen, Check, Copy, Cpu, Globe, Info, Laptop, LifeBuoy, Monitor, Plus, SunMoon } from "lucide-react";
import { Art, Fingerprint, Heading, Row } from "./components";
import { identityLabels, pairedCount } from "./feedback";
import { phone, type Diagnostic } from "./phone-identity/api";
import type { Phone } from "./phone-identity/usePhone";
import type { Navigation } from "./navigation";
import { Mark } from "./AuroraKey";

type Props = { model: Phone; nav: Navigation };

const diagnostics: [Diagnostic, Message][] = [
  ["doctor_capabilities", "capabilities"], ["doctor_identity_custody", "keyProtection"],
  ["doctor_pairing_storage", "storage"], ["doctor_create_probe", "createProbe"],
  ["doctor_run_agreement", "unwrapProbe"], ["doctor_cleanup", "cleanProbe"],
];

function Doctor({ model }: { model: Phone }) {
  const [report, setReport] = useState("");
  return <details className="card pad">
    <summary>{t("diagnostics")}</summary>
    {diagnostics.map(([command, title]) =>
      <button className="row" key={command} disabled={model.busy}
        onClick={() => model.run(t("diagnosing"), async () => {
          setReport(JSON.stringify(await phone.diagnose(command), null, 2));
          return "";
        })}>{t(title)}</button>)}
    <pre>{report}</pre>
  </details>;
}

export const themes = { system: "system", light: "light", dark: "dark" } as const;
export type Theme = keyof typeof themes;

export function lifecycleFailureKey(category: string | null, failure: "deleteFailed" | "revokeFailed"): Message {
  return category === "user_cancelled" || category === "lifecycle_cancelled" ? "actionCancelled" : failure;
}

export function Devices({ model, nav }: Props) {
  const devices = model.identity?.pairedDesktops ?? [];
  const add = () => nav.open(model.ready ? "add" : model.identity?.state === "not_configured" ? "create" : "identity");
  return <>
    <header><h1>{t("devices")}</h1>
      <button className="icon" aria-label={t("addComputer")} disabled={model.busy} onClick={add}><Plus /></button>
    </header>
    {devices.length > 0 ? <>
      <h3>{t("pairedComputers")}</h3>
      <section className="card">
        {devices.map(device => <Row key={device.handle} icon={Laptop}
          title={<bdi>{device.displayLabel || t("unnamed")}</bdi>}
          desc={device.deletionPending ? t("cleanupPending") : device.transcriptFingerprint.slice(0, 8) + " … " + device.transcriptFingerprint.slice(-8)}
          action={() => nav.open({ detail: device.handle })} />)}
      </section>
      <p>{t("checkDetails")}</p>
      <button className="btn plain" disabled={model.busy} onClick={add}><Plus />{t("addComputer")}</button>
    </> : <div className="centerpiece">
      <Art icon={Laptop} />
      <h2>{model.ready ? t("noComputers") : t("checkIdentity")}</h2>
      <p>{t("pairDescription")}</p>
      <button className="btn primary" disabled={model.busy} onClick={add}>{model.ready ? t("addComputer") : t("viewIdentity")}</button>
    </div>}
  </>;
}

export function DeviceDetail({ model, nav, handle }: Props & { handle: string }) {
  const device = model.identity?.pairedDesktops.find(d => d.handle === handle);
  function revoke() {
    void model.run(t("confirmPhone"), async () => {
      const result = await phone.revoke(handle);
      if (!result.completed) return t(lifecycleFailureKey(result.errorCategory, "revokeFailed"));
      nav.reset("devices");
      return t("revoked");
    });
  }
  return <>
    <Heading title={t("details")} back={nav.back} />
    {device ? <>
      <div className="summary">
        <Art icon={Monitor} />
        <h2><bdi>{device.displayLabel || t("unnamed")}</bdi></h2>
        <p>{t("nameWarning")}</p>
      </div>
      <section className="card pad">
        <strong>{t("pairFingerprint")}</strong>
        <Fingerprint value={device.transcriptFingerprint} />
      </section>
      <RecoveryLink nav={nav} />
      <div className="spacer" />
      <p>{t("revokeWarning")}</p>
      <button className="btn danger" disabled={model.busy || !model.ready} onClick={revoke}>
        {device.deletionPending ? t("finishCleanup") : t("revoke")}
      </button>
    </> : <p>{t("notFound")}</p>}
  </>;
}

function RecoveryLink({ nav }: { nav: Navigation }) {
  return <section className="card"><Row icon={LifeBuoy} title={t("viewRecovery")} action={() => nav.open("recovery")} /></section>;
}

function languageName(preference: Preference) {
  if (preference === "system") return t("system");
  return preference === "en" ? "English" : "简体中文";
}

export function LanguagePicker({ language, nav }: { language: LanguageSettings; nav: Navigation }) {
  return <>
    <Heading title={t("language")} back={nav.back} />
    <section className="card" role="group" aria-label={t("chooseLanguage")}>
      {(["system", "zh-CN", "en"] as const).map(value =>
        <button className="row" key={value} aria-pressed={language.preference === value}
          disabled={language.saving} onClick={() => language.sync(value)}>
          <span className="rowtext" lang={value === "system" ? undefined : value}>
            {value === "system" ? t("followSystem") : languageName(value)}
          </span>
          {language.preference === value && <Check className="accent" />}
        </button>)}
    </section>
    <p>{t("languageHint")}</p>
    {language.error && <p role="alert" className="noticeText">{t(language.error)}</p>}
  </>;
}

export function Settings({ model, nav, theme, preference }: Props & { theme: Theme; preference: Preference }) {
  const state = model.identity?.state;
  return <>
    <header><h1>{t("settings")}</h1></header>
    <section className="card profile">
      <button className="row" onClick={() => nav.open(state === "not_configured" ? "create" : "identity")}>
        <Mark size={46} />
        <span className="rowtext">{t("myIdentity")}<small>{state ? t(identityLabels[state]) : t("identityReadFailed")}</small></span>
      </button>
    </section>
    <h3>{t("security")}</h3>
    <section className="card">
      {model.ready && <Row icon={AtSign} title={t("address")} action={() => nav.open("address")} />}
      <Row icon={LifeBuoy} title={t("recovery")} action={() => nav.open("recovery")} />
    </section>
    <h3>{t("general")}</h3>
    <section className="card">
      <Row icon={SunMoon} title={t("appearance")} value={t(themes[theme])} action={() => nav.open("theme")} />
      <Row icon={Globe} title={t("language")} value={languageName(preference)} action={() => nav.open("language")} />
      <Row icon={Info} title={t("about")} action={() => nav.open("about")} />
    </section>
    {model.project?.doctorEnabled && <Doctor model={model} />}
  </>;
}

export function Appearance({ nav, theme, dark, changeTheme }: {
  nav: Navigation; theme: Theme; dark: boolean; changeTheme: (theme: Theme) => void;
}) {
  return <>
    <Heading title={t("appearance")} back={nav.back} />
    <div className="card themes" role="group" aria-label={t("appearance")}>
      {(Object.keys(themes) as Theme[]).map(name =>
        <button key={name} aria-pressed={theme === name} onClick={() => changeTheme(name)}>{t(themes[name])}</button>)}
    </div>
    <div className="summary"><Art /><h2>Lumekey</h2><p>{t(dark ? "themeDark" : "themeLight")}</p></div>
  </>;
}

export function About({ model, nav, version }: Props & { version: string | null | undefined }) {
  const project = model.project;
  return <>
    <Heading title={t("about")} back={nav.back} />
    <div className="summary">
      <Art />
      <h2>Lumekey</h2>
      <p>{t("tagline")}</p>
      <small className="app-version">
        {version === undefined ? t("versionLoading") : version ? `v${version}` : t("versionUnknown")}
        {project?.debugBuild && <span>Debug</span>}
      </small>
    </div>
    <section className="card">
      <Row icon={BookOpen} title={t("learn")} action={() => nav.open("how")} />
      <Row icon={LifeBuoy} title={t("recovery")} action={() => nav.open("recovery")} />
    </section>
    {project && <footer>{t("protocol", { version: project.protocolVersion })} · {t("transportInfo", {
      backend: project.platform === "ios" ? "Secure Enclave" : "StrongBox",
    })}</footer>}
  </>;
}

export function Identity({ model, nav }: Props) {
  const { project, identity, ready, busy, run } = model;
  const backend = project?.platform === "ios" ? "Secure Enclave" : "StrongBox";
  function remove() {
    void run(t("confirmPhone"), async () => {
      const result = await phone.deleteIdentity();
      if (!result.completed) return t(lifecycleFailureKey(result.errorCategory, "deleteFailed"));
      nav.reset("home");
      return t("deleted");
    });
  }
  return <>
    <Heading title={t("myIdentity")} back={nav.back} />
    <div className="summary">
      <Art />
      <h2>{identity ? t(identityLabels[identity.state]) : t("identityReadFailed")}</h2>
      <p>{ready ? t("privateKey") : identity?.errorCategory}</p>
    </div>
    {ready ? <section className="card">
      <Row icon={Cpu} title={t("hardware")} value={backend} />
      <Row icon={Monitor} title={t("pairedDevices")} value={pairedCount(identity)} action={() => nav.reset("devices")} />
      <Row icon={AtSign} title={t("address")} action={() => nav.open("address")} />
    </section> : <>
      {project && <p>{t("requirements", { backend })}</p>}
      <button className="btn soft" disabled={busy} onClick={model.recheck}>{t("recheck")}</button>
    </>}
    <RecoveryLink nav={nav} />
    {(ready || identity?.state === "deletion_pending") && <details className="card pad">
      <summary>{t("delete")}</summary>
      <p>{t("deleteWarning")}</p>
      <button className="btn danger" disabled={busy} onClick={remove}>{ready ? t("delete") : t("finishDeletion")}</button>
    </details>}
  </>;
}

export function Address({ model, nav }: Props) {
  const recipient = model.identity?.publicRecipient;
  return <>
    <Heading title={t("address")} back={nav.back} />
    <h3>{t("newFiles")}</h3>
    <section className="card pad summary">
      <Laptop className="accent" size={48} />
      <h2>{t("onComputer")}</h2>
      <p>{t("useV2")}</p>
      <button className="btn plain" onClick={() => nav.open("export")}>{t("showMethod")}</button>
    </section>
    {recipient && <>
      <h3>{t("legacy")}</h3>
      <section className="card pad">
        <strong>{t("legacyAddress")}</strong>
        <code>{recipient}</code>
        <small>{t("legacyHint")}</small>
        <button className="btn soft" onClick={() => model.run(t("copying"), async () => {
          await navigator.clipboard.writeText(recipient);
          return t("copied");
        })} disabled={model.busy}><Copy />{t("copyV1")}</button>
      </section>
    </>}
  </>;
}

export function ExportAddress({ nav }: { nav: Navigation }) {
  return <>
    <Heading title={t("getAddress")} back={nav.back} />
    <p>{t("exportHelp")}</p>
    {["phone", "tag"].map(type => <section className="card pad" key={type}>
      <strong>{type === "phone" ? t("phoneV2") : t("tag")}</strong>
      <code>age-plugin-phone recipients -i "&lt;{t("stubPath")}&gt;" --recipient-type {type}</code>
      <small>{type === "phone" ? t("boundPair") : t("boundTag")}</small>
    </section>)}
  </>;
}
