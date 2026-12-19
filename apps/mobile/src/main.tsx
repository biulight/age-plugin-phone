import { t } from "./i18n";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { getVersion } from "@tauri-apps/api/app";
import { House, Monitor, Settings as Gear, X } from "lucide-react";
import { Home } from "./Home";
import {
  About, Address, Appearance, DeviceDetail, Devices, ExportAddress, Identity, LanguagePicker, Settings, type Theme,
} from "./Management";
import { Create, Created, How, Recovery, Welcome } from "./Setup";
import { AddDevice, Pairing } from "./Pairing";
import { useAndroidBack, type Navigation, type Screen } from "./navigation";
import { useLanguage } from "./useLanguage";
import { usePhone } from "./phone-identity/usePhone";
import "./styles.css";

const tabs = [
  ["home", "home", House],
  ["devices", "devices", Monitor],
  ["settings", "settings", Gear],
] as const;


function initialTheme(): Theme {
  try {
    const saved = localStorage.getItem("lumekey.theme");
    if (saved === "dark" || saved === "light") return saved;
  } catch { /* Storage can be unavailable in a WebView. */ }
  return "system";
}

function App() {
  const language = useLanguage();
  const model = usePhone();
  const [stack, setStack] = useState<Screen[]>(["home"]);
  const page = stack[stack.length - 1];
  const [version, setVersion] = useState<string | null>();
  useEffect(() => {
    if (page !== "about") return;
    let active = true;
    void getVersion().catch(() => null).then(value => {
      if (active) setVersion(value);
    });
    return () => { active = false; };
  }, [page]);
  const nav: Navigation = {
    open: screen => { model.dismiss(); setStack(previous => [...previous, screen]); },
    reset: screen => { model.dismiss(); setStack([screen]); },
    back: () => {
      if (model.pending) return;
      model.dismiss();
      setStack(previous => previous.length > 1 ? previous.slice(0, -1) : ["home"]);
    },
  };
  const atRoot = stack.length === 1;
  const firstUse = page === "home" && !!model.project && model.identity?.state === "not_configured";
  const pairing = typeof page === "object" && "pair" in page;
  useAndroidBack(model.project?.platform === "android" && page !== "home" && !model.pending,
    page === "created" ? () => nav.reset("home") : nav.back);
  const [theme, setTheme] = useState(initialTheme);
  const [dark, setDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const query = matchMedia("(prefers-color-scheme: dark)");
    const update = () => setDark(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  function changeTheme(value: Theme) {
    setTheme(value);
    try { localStorage.setItem("lumekey.theme", value); } catch { /* Keep the session preference. */ }
  }

  const isDark = theme === "system" ? dark : theme === "dark";
  function screen() {
    switch (page) {
      case "home": return firstUse ? <Welcome nav={nav} /> :
        <Home model={model} devices={() => model.identity?.pairedDesktops.some(d => !d.deletionPending)
          ? nav.reset("devices") : nav.open("add")} settings={() => nav.open("identity")} />;
      case "devices": return <Devices model={model} nav={nav} />;
      case "settings": return <Settings model={model} nav={nav} theme={theme} preference={language.preference} />;
      case "language": return <LanguagePicker nav={nav} language={language} />;
      case "theme": return <Appearance nav={nav} theme={theme} changeTheme={changeTheme} dark={isDark} />;
      case "about": return <About model={model} nav={nav} version={version} />;
      case "identity": return <Identity model={model} nav={nav} />;
      case "address": return <Address model={model} nav={nav} />;
      case "export": return <ExportAddress nav={nav} />;
      case "recovery": return <Recovery nav={nav} />;
      case "how": return <How nav={nav} />;
      case "create": return <Create model={model} nav={nav} />;
      case "created": return <Created model={model} nav={nav} />;
      case "add": return <AddDevice model={model} nav={nav} />;
      default: return "pair" in page
        ? <Pairing theme={isDark ? "dark" : "light"} model={model} nav={nav} method={page.pair} />
        : <DeviceDetail model={model} nav={nav} handle={page.detail} />;
    }
  }
  const showPending = model.pending && !pairing && page !== "create" && page !== "created";
  return <div className="phone" data-theme={isDark ? "dark" : "light"}>
    <div className="scroll" key={typeof page === "string" ? page : stack.length}>
      <main>{screen()}</main>
    </div>
    {(showPending || model.notice) && <div className="notice" role="status">
      {model.pending || model.notice}
      {!model.pending && <button className="icon" aria-label={t("dismiss")} onClick={model.dismiss}><X /></button>}
    </div>}
    {atRoot && !firstUse && <nav aria-label={t("navigation")}>
      {tabs.map(([key, label, Icon]) => <button key={key}
        aria-current={page === key ? "page" : undefined} onClick={() => nav.reset(key)}>
        <span><Icon /></span>{t(label)}
      </button>)}
    </nav>}
  </div>;
}

createRoot(document.getElementById("app")!).render(<App />);
