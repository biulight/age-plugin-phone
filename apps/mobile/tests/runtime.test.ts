import { afterEach, expect, test } from "bun:test";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createRuntimeReader, lastRequestText, type PhoneRuntimeStatus } from "../src/phone-identity/runtime";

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
  expect(lastRequestText(status)).toContain("Start a new decryption");
  const recovering = { ...status, wifi: { ...status.wifi, state: "suspended" as const } };
  expect(lastRequestText(recovering)).toContain("Once Wi-Fi is listening");
  expect(lastRequestText(recovering)).toContain("Request cancelled");
  expect(lastRequestText({
    ...status,
    currentRequest: {
      phase: "verifying", transport: "wifi", desktopLabel: "device",
      requestFingerprint: "a".repeat(64), deadlineUnixMs: 5000,
    },
  })).not.toContain("Start a new decryption");
});

test("phone feedback distinguishes local outcomes without claiming desktop success", () => {
  for (const [outcome, text] of [
    ["response_sent", "Response sent."],
    ["connection_lost", "Connection interrupted."],
    ["timed_out", "Request timed out."],
    ["interrupted", "left the foreground"],
    ["failed", "Request failed."],
  ] as const) {
    const result = lastRequestText({
      ...status,
      lastRequest: { transport: "wifi", outcome, finishedAtUnix: 123 },
    });
    expect(result).toContain(text);
    expect(result).not.toContain("decrypted");
  }
});
