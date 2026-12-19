import { afterEach, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import i18n, { fallbackLocale, t, type Message } from "../src/i18n";
import en from "../src/locales/en.json";
import zhCN from "../src/locales/zh-CN.json";
import { headline, lastRequest } from "../src/feedback";
import { LanguagePicker, ExportAddress } from "../src/Management";
import { Welcome } from "../src/Setup";
import { pairingFailureKey } from "../src/Pairing";
import type { PhoneRuntimeStatus } from "../src/phone-identity/runtime";

const nav = { open() {}, reset() {}, back() {} };
const initial = i18n.language;
afterEach(async () => { await i18n.changeLanguage(initial); });

test("both catalogs provide the same nonempty messages and interpolation variables", () => {
  expect(Object.keys(en).sort()).toEqual(Object.keys(zhCN).sort());
  const variables = (s: string) => (s.match(/\{\{[^{}]+\}\}/g) ?? []).sort();
  for (const key of Object.keys(en) as Message[]) {
    expect(en[key].trim(), key).not.toBe("");
    expect(zhCN[key].trim(), key).not.toBe("");
    expect(variables(zhCN[key]), key).toEqual(variables(en[key]));
  }
});

test("the initial WebView locale respects script before region and falls back to English", () => {
  for (const tag of ["zh", "zh-CN", "zh-SG", "zh-Hans-TW"]) expect(fallbackLocale(tag)).toBe("zh-CN");
  for (const tag of ["zh-Hant-CN", "zh-TW", "zh-HK", "fr-FR", "invalid_tag"]) expect(fallbackLocale(tag)).toBe("en");
});

test("pairing distinguishes QR timeouts, interrupted scans and explicit cancellation", async () => {
  for (const locale of ["en", "zh-CN"]) {
    await i18n.changeLanguage(locale);
    for (const code of ["scan_timeout", "qr_timeout", "timeout", "pairing_timeout"]) {
      expect(t(pairingFailureKey(code))).toBe(t("pairTimeout"));
    }
    expect(t(pairingFailureKey("lifecycle_cancelled"))).toBe(t("pairBackground"));
    expect(t(pairingFailureKey("user_cancelled"))).toBe(t("pairCancelled"));
    expect(t(pairingFailureKey("wifi_transport_failure"))).toBe(t("wifiFailed"));
  }
});

test("changing language refreshes status and retry guidance without changing the native result", async () => {
  const runtime: PhoneRuntimeStatus = {
    revision: 1, currentRequest: null,
    wifi: { enabled: true, networkReady: true, state: "listening", errorCategory: null },
    lastRequest: { transport: "wifi", outcome: "connection_lost", finishedAtUnix: 1 },
  };
  await i18n.changeLanguage("zh-CN");
  expect(lastRequest(runtime).title).toBe("连接中断");
  const timeout = pairingFailureKey("pairing_timeout");
  expect(t(timeout)).toContain("已超时");
  await i18n.changeLanguage("en");
  expect(lastRequest(runtime).title).toBe("Connection lost");
  expect(lastRequest(runtime).hint).toContain("Start a new decryption");
  expect(headline(null, runtime)[0]).toBe("Can't read phone identity");
  expect(t("verifySecondsLeft", { seconds: 5 })).toContain("5");
  expect(t(pairingFailureKey("user_cancelled"))).toContain("cancelled");
  expect(t(timeout)).toContain("timed out");
  expect(t(pairingFailureKey("usb_transport_failed"))).toContain("computer first");
  runtime.wifi.networkReady = false;
  expect(lastRequest(runtime).hint).toContain("Once listening resumes");
  runtime.lastRequest!.outcome = "response_sent";
  expect(lastRequest(runtime).title).toBe("Response sent");
  expect(lastRequest(runtime).hint).toContain("on your computer");
});

test("retries follow transport, failure stage and current Wi-Fi readiness in both locales", async () => {
  for (const locale of ["en", "zh-CN"] as const) {
    await i18n.changeLanguage(locale);
    const status: PhoneRuntimeStatus = {
      revision: 1, currentRequest: null,
      wifi: { enabled: true, networkReady: true, state: "listening", errorCategory: null },
      lastRequest: { transport: "wifi", outcome: "send_timed_out", finishedAtUnix: 1 },
    };
    const last = status.lastRequest!;
    for (const outcome of ["connection_lost", "send_timed_out"] as const) {
      last.outcome = outcome;
      expect(lastRequest(status).hint).toContain("Wi-Fi");
      status.wifi.state = "suspended";
      expect(lastRequest(status).hint).toBe(t("retryLater"));
      status.wifi.enabled = false;
      expect(lastRequest(status).hint).toContain(locale === "en" ? "Turn on" : "开启");
      last.transport = "usb";
      expect(lastRequest(status).hint).toContain("USB");
      last.transport = "wifi";
      status.wifi.state = "listening";
      status.wifi.enabled = true;
    }
    last.outcome = "timed_out";
    const verify = lastRequest(status);
    last.outcome = "request_expired";
    expect(lastRequest(status).title).toBe(locale === "en" ? "Request expired" : "请求已过期");
    expect(lastRequest(status).hint).not.toBe(verify.hint);
    last.transport = "qr";
    expect(lastRequest(status).hint).toBe(t("retryQr"));
  }
});

test("onboarding exposes the picker and the two CLI recipient types are preserved", async () => {
  for (const locale of ["zh-CN", "en"] as const) {
    await i18n.changeLanguage(locale);
    const picker = renderToStaticMarkup(<LanguagePicker language={{
      preference: locale, saving: false, error: undefined, sync: async () => {},
    }} nav={nav} />);
    expect(picker).toContain("简体中文");
    expect(picker).toContain("English");
    expect(picker).toContain(t("followSystem"));
    expect(picker.match(/aria-pressed="true"/g)).toHaveLength(1);
    expect(picker).toContain(`aria-pressed="true"><span class="rowtext" lang="${locale}"`);
    expect(renderToStaticMarkup(<Welcome nav={nav} />)).toContain(t("language"));
    const markup = renderToStaticMarkup(<ExportAddress nav={nav} />);
    expect(markup).toContain("age-plugin-phone recipients -i");
    expect(markup).toContain("--recipient-type phone");
    expect(markup).toContain("--recipient-type tag");
  }
});
