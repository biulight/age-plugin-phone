import { afterEach, beforeEach, expect, test } from "bun:test";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createRuntimeReader, type PhoneRuntimeStatus } from "../src/phone-identity/runtime";

import { headline, lastRequest, pairedCount } from "../src/feedback";
import type { IdentityStatusReport } from "../src/phone-identity/api";

import i18n from "../src/i18n";

beforeEach(() => { void i18n.changeLanguage("zh-CN"); });

const status: PhoneRuntimeStatus = {
  revision: 2,
  wifi: { enabled: true, state: "listening", networkReady: true, errorCategory: null },
  currentRequest: null,
  lastRequest: { transport: "wifi", outcome: "cancelled", finishedAtUnix: 123 },
};

afterEach(() => {
  if ("window" in globalThis) {
    clearMocks();
    Reflect.deleteProperty(globalThis, "window");
  }
});

test("an older query cannot overwrite a newer result or raise a stale error", async () => {
  Object.assign(globalThis, { window: { crypto: globalThis.crypto } });
  const delayed = Promise.withResolvers<PhoneRuntimeStatus>();
  const failed = Promise.withResolvers<PhoneRuntimeStatus>();
  const replies = [delayed.promise, failed.promise, status];
  mockIPC((command) => {
    expect(command).toBe("plugin:phone-identity|runtime_status");
    return replies.shift();
  });
  const rendered: PhoneRuntimeStatus[] = [];
  const reader = createRuntimeReader((value) => rendered.push(value));
  const older = reader.refresh();
  const broken = reader.refresh();
  await reader.refresh();
  delayed.resolve({ ...status, revision: 1, lastRequest: null });
  failed.reject(new Error("delayed failure"));
  await Promise.all([older, broken]);
  expect(rendered).toEqual([status]);
});

test("the retry hint follows listener readiness without changing the last result", () => {
  expect(lastRequest(status).hint).toBe("请在电脑上重新发起解密");
  const recovering = { ...status, wifi: { ...status.wifi, state: "suspended" as const } };
  expect(lastRequest(recovering).hint).toContain("恢复监听后");
  expect(lastRequest(recovering).title).toContain("已取消");
  expect(lastRequest({
    ...status,
    currentRequest: {
      phase: "verifying", transport: "wifi", desktopLabel: "device",
      requestFingerprint: "a".repeat(64), deadlineUnixMs: 5000,
    },
  }).hint).toBe("");
});

test("phone feedback distinguishes local outcomes without claiming desktop success", () => {
  for (const [outcome, text] of [
    ["response_sent", "已发送响应"],
    ["connection_lost", "连接中断"],
    ["timed_out", "验证已超时"],
    ["interrupted", "离开前台"],
    ["failed", "请求失败"],
  ] as const) {
    const result = lastRequest({
      ...status,
      lastRequest: { transport: "wifi", outcome, finishedAtUnix: 123 },
    });
    expect(result.title).toContain(text);
    expect(result.title + result.hint).not.toContain("解密成功");
  }
});

const identity: IdentityStatusReport = {
  state: "ready", publicRecipient: null, recoveryRequired: true, errorCategory: null,
  pairedDesktops: [{ handle: "one", displayLabel: "PC", deletionPending: false, transcriptFingerprint: "1".repeat(64) }],
};

test("only a usable pairing and a live listener show readiness", () => {
  expect(headline(identity, status)[0]).toBe("等待验证请求");
  expect(headline(identity, null)[0]).toBe("无法获取监听状态");
  expect(headline({ ...identity, state: "not_configured" }, status)[0]).toBe("创建手机身份");
  const pending = { ...identity, pairedDesktops: [{ ...identity.pairedDesktops[0], deletionPending: true }] };
  expect(pairedCount(pending)).toBe(0);
  expect(headline(pending, status)[0]).toBe("添加第一台电脑");
  for (const [change, title] of [
    [{ enabled: false }, "自动监听已关闭"],
    [{ networkReady: false }, "等待 Wi-Fi 连接"],
    [{ state: "suspended" }, "正在恢复监听"],
    [{ errorCategory: "unavailable" }, "监听暂不可用"],
  ] as const) {
    const snapshot = { ...status, wifi: { ...status.wifi, ...change } };
    expect(headline(identity, snapshot)[0]).toBe(title);
    expect(lastRequest(snapshot).title).toBe("请求已取消");
    expect(lastRequest(snapshot).hint).toContain("恢复监听后");
  }
});

test("a busy socket alone does not imply an authenticated verification request", () => {
  const handling = { ...status, wifi: { ...status.wifi, state: "handling_request" as const } };
  expect(headline(identity, handling)[0]).toBe("正在处理连接");
  expect(lastRequest(handling).hint).toBe("");
  for (const [phase, title] of [["verifying", "收到验证请求"], ["sending_response", "正在发送响应"]] as const) {
    const currentRequest = { phase, transport: "wifi" as const, desktopLabel: "example", requestFingerprint: "a".repeat(64), deadlineUnixMs: 1 };
    expect(headline(identity, { ...handling, currentRequest })[0]).toBe(title);
  }
});
