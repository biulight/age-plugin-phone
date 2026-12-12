import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";
import zhCN from "./locales/zh-CN.json";

export type Message = keyof typeof en;
export type Locale = "en" | "zh-CN";
export type Preference = "system" | Locale;

export function fallbackLocale(tag: string): Locale {
  try {
    const locale = new Intl.Locale(tag);
    return locale.language === "zh" && locale.maximize().script === "Hans" ? "zh-CN" : "en";
  } catch {
    return "en";
  }
}

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, "zh-CN": { translation: zhCN satisfies Record<Message, string> } },
  lng: fallbackLocale(globalThis.navigator?.language ?? "en"),
  fallbackLng: "en",
  load: "currentOnly",
  initAsync: false,
  interpolation: { escapeValue: false }, // React escapes text nodes.
});

export function t(key: Message, values?: Record<string, string | number>) {
  return values ? i18n.t(key, values) : i18n.t(key);
}

export default i18n;
