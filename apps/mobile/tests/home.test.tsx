import { beforeEach, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Heading } from "../src/components";
import { Home } from "../src/Home";
import { AddDevice, pairingFailureKey } from "../src/Pairing";
import { About, DeviceDetail, Settings, lifecycleFailureKey } from "../src/Management";
import type { Phone } from "../src/phone-identity/usePhone";

import i18n, { t } from "../src/i18n";

beforeEach(() => { void i18n.changeLanguage("zh-CN"); });

const noop = () => {};
const nav = { open: noop, reset: noop, back: noop };

function fixture(platform: "android" | "ios"): Phone {
  return {
    project: {
      platform, debugBuild: false, doctorEnabled: false, keyBackend: "test", stage: "test",
      protocolVersion: 1, wifiTransport: "wifi", bleTransport: "none",
    },
    identity: {
      state: "ready", recoveryRequired: true, publicRecipient: null, errorCategory: null,
      pairedDesktops: [{
        displayLabel: "<b>example</b>", handle: "internal-handle",
        transcriptFingerprint: "1".repeat(32) + "2".repeat(32), deletionPending: false,
      }],
    },
    runtime: {
      revision: 1, wifi: { enabled: true, state: "listening", errorCategory: null },
      currentRequest: null, lastRequest: null,
    },
    busy: false, ready: true, pending: "", notice: "",
    run: async () => {}, dismiss: noop, toggleWifi: noop, recheck: noop,
  };
}

const home = (model: Phone) => renderToStaticMarkup(<Home model={model} devices={noop} settings={noop} />);

test("a waiting pairing keeps the same subheading without a focusable back action", () => {
  const title = t("pairWifi");
  const initial = renderToStaticMarkup(<Heading title={title} back={nav.back} />);
  const waiting = renderToStaticMarkup(<Heading title={title} />);
  for (const markup of [initial, waiting]) {
    expect(markup).toContain('class="subhead"');
    expect(markup).toContain(`<h1>${title}</h1>`);
  }
  expect(initial).toContain(`aria-label="${t("back")}"`);
  expect(waiting).not.toContain("<button");
});

test("About distinguishes the application version, protocol and native debug build", () => {
  const model = fixture("android");
  const about = (version: string | null) => renderToStaticMarkup(<About model={model} nav={nav} version={version} />);
  const release = about("3.4.5-beta.1");
  expect(release).toContain("v3.4.5-beta.1");
  expect(release).toContain("实验协议 v1");
  expect(release).not.toContain("Debug");
  expect(about(null)).toContain("版本信息暂不可用");
  model.project!.debugBuild = true;
  expect(about("3.4.5")).toContain("Debug");
});

test("iOS shows native Wi-Fi outcomes and QR actions without USB or debug controls", () => {
  const model = fixture("ios");
  expect(home(model)).toContain("扫码验证");
  expect(home(model)).toContain("等待验证请求");
  expect(home(model)).toContain("上次请求");
  model.runtime!.lastRequest = { transport: "wifi", outcome: "connection_lost", finishedAtUnix: 1 };
  model.runtime!.wifi.networkReady = false;
  expect(home(model)).toContain("连接中断");
  expect(home(model)).toContain("恢复监听后");
  model.runtime!.wifi.networkReady = true;
  expect(home(model)).toContain(t("retryWifi"));
  expect(renderToStaticMarkup(<AddDevice model={model} nav={nav} />)).not.toContain("USB");
  expect(renderToStaticMarkup(<Settings model={model} theme="system" preference="system" nav={nav} />)).not.toContain("开发诊断");
});

test("only an iOS listener failure suggests checking Local Network access", async () => {
  for (const [locale, path] of [
    ["zh-CN", "设置 → 隐私与安全性 → 本地网络"],
    ["en", "Settings → Privacy &amp; Security → Local Network"],
  ]) {
    await i18n.changeLanguage(locale);
    const model = fixture("ios");
    const wifi = model.runtime!.wifi;
    wifi.state = "suspended";
    wifi.networkReady = true;
    wifi.errorCategory = "wifi_listener_unavailable";
    expect(home(model)).toContain(path);
    expect(home(model)).not.toContain(t("checkNetwork"));

    const android = fixture("android");
    android.runtime!.wifi = { ...wifi };
    expect(home(android)).toContain(t("checkNetwork"));
    expect(home(android)).not.toContain(path);

    wifi.networkReady = false;
    expect(home(model)).toContain(t("reconnect"));
    expect(home(model)).not.toContain(path);
    wifi.networkReady = true;
    wifi.errorCategory = "other";
    expect(home(model)).toContain(t("checkNetwork"));
    expect(home(model)).not.toContain(path);
    wifi.errorCategory = null;
    wifi.state = "listening";
    expect(home(model)).toContain(t("listeningHint"));
    expect(home(model)).not.toContain(path);
  }
});

test("pending cleanup retains the full fingerprint and native action, never renders handles or label markup", () => {
  const model = fixture("android");
  model.identity!.pairedDesktops[0].deletionPending = true;
  expect(home(model)).toContain("添加第一台电脑");
  const markup = renderToStaticMarkup(<DeviceDetail model={model} nav={nav} handle="internal-handle" />);
  expect(markup).toContain("完成清理");
  expect(markup).toContain("&lt;b&gt;example&lt;/b&gt;");
  expect(markup).not.toContain("internal-handle");
  expect(markup).toContain(["1", "1", "2", "2"].map(digit => digit.repeat(16)).join(" "));
});

test("request details come only from a live snapshot and cannot approve in the WebView", () => {
  const model = fixture("android");
  model.runtime!.wifi.state = "handling_request";
  model.busy = true;
  expect(home(model)).not.toContain("请求指纹");
  model.runtime!.currentRequest = {
    desktopLabel: "<em>PC</em>", deadlineUnixMs: 1, phase: "verifying",
    transport: "wifi", requestFingerprint: "a".repeat(64),
  };
  const markup = home(model);
  expect(markup).toContain("&lt;em&gt;PC&lt;/em&gt;");
  expect(markup).toContain("正在等待处理结果");
  expect(markup).not.toContain("已超时");
  expect(markup).not.toContain("同意");
  model.runtime = null;
  expect(home(model)).not.toContain("请求指纹");
  expect(home(model)).toContain("状态未知");
});

test("pairing failures distinguish cancellation, timeout and route-specific retry order", () => {
  expect(t(pairingFailureKey("user_cancelled"))).toContain("已取消");
  expect(t(pairingFailureKey("pairing_timeout"))).toContain("已超时");
  expect(t(pairingFailureKey("confirmation_timeout"))).toContain("已超时");
  expect(t(pairingFailureKey("usb_transport_failed"))).toContain("先在电脑");
  expect(t(pairingFailureKey("wifi_transport_failed"))).toContain("检查网络");
  expect(t(pairingFailureKey("lifecycle_cancelled"))).toContain("前台");
  expect(t(pairingFailureKey("unknown"))).not.toContain("已保存");
});

test("dismissed native confirmations are distinct from an incomplete destructive operation", () => {
  for (const failure of ["deleteFailed", "revokeFailed"] as const) {
    for (const category of ["lifecycle_cancelled", "user_cancelled"]) {
      expect(t(lifecycleFailureKey(category, failure))).toContain("已取消");
    }
    for (const category of ["storage_unavailable", "operation_active", null]) {
      expect(lifecycleFailureKey(category, failure)).toBe(failure);
    }
  }
});

test("the countdown names the native phase and the deadline cannot claim a result", async () => {
  const model = fixture("android");
  const label = "<script>" + "A".repeat(100);
  const request = {
    desktopLabel: label, deadlineUnixMs: Date.now() + 25_000, phase: "verifying" as const,
    transport: "wifi" as const, requestFingerprint: "a".repeat(64),
  };
  for (const language of ["en", "zh-CN"]) {
    await i18n.changeLanguage(language);
    model.runtime!.currentRequest = request;
    const verifying = home(model);
    expect(verifying).toContain(language === "en" ? "to verify" : "验证剩余");
    expect(verifying).toContain("<bdi>&lt;script&gt;" + "A".repeat(100) + "</bdi>");
    model.runtime!.currentRequest = { ...request, phase: "sending_response" };
    const sending = home(model);
    expect(sending).toContain(language === "en" ? "to send" : "发送剩余");
    expect(sending).not.toContain(t("checkComputer"));
    model.runtime!.currentRequest.deadlineUnixMs = 1;
    expect(home(model)).toContain(t("waitingResult"));
    expect(home(model)).not.toContain(t("sendTimedOut"));
  }
});

test("the live transport and previous result are independent in both languages", async () => {
  const model = fixture("android");
  const runtime = model.runtime!;
  runtime.wifi.state = "suspended";
  runtime.lastRequest = { transport: "qr", outcome: "response_displayed", finishedAtUnix: 1 };
  runtime.currentRequest = {
    desktopLabel: "computer", deadlineUnixMs: 1, phase: "verifying",
    transport: "usb", requestFingerprint: "a".repeat(64),
  };
  for (const language of ["en", "zh-CN"]) {
    await i18n.changeLanguage(language);
    const markup = home(model);
    expect(markup).toContain(`USB · ${t("untrusted")}`);
    expect(markup).toContain(`${t("lastRequest")} · ${t("qrCode")}`);
    expect(markup).toContain(t("displayed"));
    expect(markup).not.toContain(t("sent"));
    expect(markup).not.toContain(t("pauseInterrupts"));
    expect(markup).toMatch(/<button[^>]*disabled[^>]*role="switch"/);
  }
  runtime.currentRequest.transport = "wifi";
  expect(home(model)).toContain(t("pauseInterrupts"));
  runtime.currentRequest = { ...runtime.currentRequest, transport: "qr", phase: "displaying_response" };
  runtime.lastRequest = { transport: "wifi", outcome: "cancelled", finishedAtUnix: 2 };
  const qr = home(model);
  expect(qr).toContain(t("showingQr"));
  expect(qr).toContain(t("scanResponse"));
  expect(qr).toContain("上次请求 · Wi-Fi");
  expect(qr).not.toContain(t("waitingResult"));
  expect(qr).not.toContain(t("retryLater"));
});
