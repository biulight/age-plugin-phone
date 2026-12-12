import { invoke } from "@tauri-apps/api/core";
import {
  createRuntimeReader, lastRequestText, readWifiStatus, setWifiAutoListen,
  type PhoneRuntimeStatus, type WifiAutoListenStatus,
} from "./phone-identity/runtime";
import "./styles.css";

interface ProjectStatus { platform: "android" | "ios"; stage: string; protocolVersion: number; wifiTransport: string; bleTransport: string; keyBackend: string; doctorEnabled: boolean; }
interface PairedDesktopSummary { handle: string; displayLabel: string; transcriptFingerprint: string; deletionPending: boolean; }
interface IdentityStatusReport {
  state: "ready" | "not_configured" | "deletion_pending" | "unavailable" | "unsupported";
  publicRecipient: string | null; pairedDesktops: PairedDesktopSummary[];
  recoveryRequired: boolean; errorCategory: string | null;
}
interface PhonePairingReport { paired: boolean; transcriptFingerprint: string | null; errorCategory: string | null; }
interface PhoneUnwrapReport { authenticated: boolean; responseDisplayed: boolean; requestFingerprint: string | null; errorCategory: string | null; }
interface LifecycleReport { completed: boolean; state: string; errorCategory: string | null; }

const root = document.querySelector<HTMLElement>("#app");
if (!root) throw new Error("missing application root");
root.innerHTML = `
<main class="shell">
  <header class="hero"><div><p class="eyebrow">AGE IDENTITY · ALPHA</p><h1>Phone identity</h1></div><span class="state state-loading" id="identity-state">Loading</span></header>
  <p class="summary" id="security-summary">Your long-term identity stays in phone secure hardware. Every file-key unwrap needs fresh biometric verification.</p>
  <section class="card"><div class="card-heading"><div><p class="kicker">IDENTITY</p><h2>Public recipient</h2></div><button class="quiet compact" id="copy-recipient" hidden>Copy</button></div><p class="recipient empty" id="recipient">Checking this phone…</p><button class="primary full" id="create-identity" hidden>Create StrongBox identity</button></section>
  <section class="card"><div class="card-heading"><div><p class="kicker">TRANSPORT & ACTIONS</p><h2>Pair or approve</h2></div></div><p class="card-copy" id="transport-copy">Wi-Fi discovery and listeners are available only while this app is in the foreground; every unwrap still needs a fresh phone biometric.</p><p class="card-copy">For Wi-Fi, tap Pair here first, then start setup on your computer. Compare the full fingerprint on both devices.</p>
    <p class="card-copy" id="usb-order">For Developer USB, start setup on your computer before tapping Pair here.</p>
    <div class="action-grid"><button class="primary" id="pair-usb" data-product-action="pair_phone_usb">Pair · USB</button><button data-product-action="pair_phone_wifi">Pair · Wi-Fi</button><button data-product-action="pair_phone">Pair · QR</button><button id="wifi-auto-listen">Enable · Wi-Fi auto-listen</button><button data-product-action="unwrap_phone">Approve · QR</button></div><p class="result" id="wifi-status" aria-live="polite">Checking Wi-Fi…</p>
    <div id="wifi-requests" hidden>
      <div id="current-request" hidden>
        <p class="result" id="request-phase" aria-live="polite"></p>
        <p class="result">Desktop label (untrusted) · <bdi id="request-label"></bdi></p>
        <details><summary>Request fingerprint</summary><code id="request-fingerprint"></code></details>
      </div>
      <h3>Last Wi-Fi request</h3>
      <p class="result" id="last-request" aria-live="polite"></p>
    </div>
    <p class="result" id="operation-result" aria-live="polite"></p></section>
  <section class="card"><div class="card-heading"><div><p class="kicker">ACCESS</p><h2>Paired desktops</h2></div><span class="count" id="desktop-count">0</span></div><div class="desktop-list" id="desktop-list"><p class="empty">No paired desktops.</p></div></section>
  <section class="card recovery"><p class="kicker">RECOVERY</p><h2>Keep an independent recipient</h2><p class="card-copy">Important data must also be encrypted to a recovery recipient that does not depend on this phone or the paired desktop TPM. Replacing either device does not migrate old ciphertext.</p></section>
  <details class="card danger-zone"><summary>Identity deletion and recovery guidance</summary><p>Deleting the app or identity permanently removes access through this phone. Ciphertexts are not deleted. Verify recovery first.</p><button class="danger full" id="delete-identity">Delete phone identity…</button></details>
  <details class="card doctor" id="doctor" hidden><summary>Development Doctor</summary><p class="card-copy">Synthetic diagnostics only. Reports exclude paths, aliases, protocol payloads, QR contents, and key material.</p><div class="doctor-actions"><button data-doctor="doctor_capabilities">Capabilities</button><button data-doctor="doctor_identity_custody">Key custody</button><button data-doctor="doctor_pairing_storage">Pairing storage</button><button data-doctor="doctor_create_probe">Create probe</button><button data-doctor="doctor_run_agreement">Run unwrap probe</button><button class="danger" data-doctor="doctor_cleanup">Delete probe</button></div><pre id="doctor-report">No diagnostic has run.</pre></details>
  <footer id="build-status">Protocol status unavailable.</footer>
</main>`;

const byId = <T extends HTMLElement>(id: string): T | null => document.querySelector<T>(`#${id}`);
const stateBadge = byId<HTMLElement>("identity-state");
const recipient = byId<HTMLElement>("recipient");
const copyRecipient = byId<HTMLButtonElement>("copy-recipient");
const createIdentity = byId<HTMLButtonElement>("create-identity");
const desktopList = byId<HTMLElement>("desktop-list");
const desktopCount = byId<HTMLElement>("desktop-count");
const operationResult = byId<HTMLElement>("operation-result");
const wifiAutoListenButton = byId<HTMLButtonElement>("wifi-auto-listen");
const deleteIdentity = byId<HTMLButtonElement>("delete-identity");
const doctor = byId<HTMLElement>("doctor");
const doctorReport = byId<HTMLElement>("doctor-report");
const buildStatus = byId<HTMLElement>("build-status");
const securitySummary = byId<HTMLElement>("security-summary");
const transportCopy = byId<HTMLElement>("transport-copy");
const pairUsb = byId<HTMLButtonElement>("pair-usb");
const productButtons = Array.from(document.querySelectorAll<HTMLButtonElement>("[data-product-action]"));
const doctorButtons = Array.from(document.querySelectorAll<HTMLButtonElement>("[data-doctor]"));
let currentStatus: IdentityStatusReport | null = null;
let operationBusy = false;
let wifiAutoListenStatus: WifiAutoListenStatus | null = null;
let platform: ProjectStatus["platform"] | undefined;
const reader = createRuntimeReader(renderRuntime);
let legacyRead = 0;

function isBusy(): boolean { return operationBusy || wifiAutoListenStatus?.state === "handling_request"; }

function renderControlAvailability(): void {
  const busy = isBusy();
  productButtons.forEach((button) => {
    button.disabled = !platform || busy || currentStatus?.state !== "ready";
  });
  doctorButtons.forEach((button) => { button.disabled = busy; });
  if (wifiAutoListenButton) wifiAutoListenButton.disabled = operationBusy || !wifiAutoListenStatus;
  desktopList?.querySelectorAll("button").forEach((button) => { button.disabled = busy; });
  if (createIdentity) createIdentity.disabled = busy;
  if (deleteIdentity) deleteIdentity.disabled = busy || !currentStatus || !["ready", "deletion_pending"].includes(currentStatus.state);
}

function setBusy(value: boolean): void {
  operationBusy = value;
  renderControlAvailability();
}

function setText(id: string, text: string): void {
  const element = byId(id);
  if (element && element.textContent !== text) element.textContent = text;
}

function renderRuntime(status: PhoneRuntimeStatus): void {
  renderWifiAutoListen(status.wifi);
  const current = status.currentRequest;
  const section = byId("wifi-requests");
  const active = byId("current-request");
  if (section) section.hidden = false;
  if (active) active.hidden = !current;
  const phase = current?.phase === "sending_response" ? "Sending response" : "Waiting for system verification";
  const deadline = current && new Date(current.deadlineUnixMs).toLocaleTimeString();
  setText("request-phase", current ? `${phase} · deadline ${deadline}` : "");
  setText("request-label", current ? current.desktopLabel || "Unnamed desktop" : "");
  setText("request-fingerprint", current ? shortFingerprint(current.requestFingerprint) : "");
  setText("last-request", lastRequestText(status));
}

function renderWifiAutoListen(status: WifiAutoListenStatus): void {
  wifiAutoListenStatus = status;
  if (wifiAutoListenButton) {
    wifiAutoListenButton.textContent = status.enabled ? "Pause · Wi-Fi auto-listen" : "Enable · Wi-Fi auto-listen";
    wifiAutoListenButton.classList.toggle("danger", status.enabled);
  }
  const labels: Record<WifiAutoListenStatus["state"], string> = {
    disabled: "Wi-Fi auto-listen is disabled.",
    waiting_for_prerequisites: "Waiting for a ready identity and a paired desktop.",
    listening: "Wi-Fi is listening on port 47140. Keep this app in the foreground.",
    handling_request: "Wi-Fi is busy. Pausing closes this connection.",
    suspended: "Wi-Fi listening is temporarily suspended.",
  };
  const label = status.enabled && status.networkReady === false
    ? "Waiting for a Wi-Fi network with IPv4."
    : labels[status.state];
  setText("wifi-status", status.errorCategory ? `${label} (${status.errorCategory})` : label);
  renderControlAvailability();
}

function shortFingerprint(value: string): string {
  return `${value.slice(0, 16)} ${value.slice(16, 32)}\n${value.slice(32, 48)} ${value.slice(48)}`;
}

function renderIdentity(status: IdentityStatusReport): void {
  currentStatus = status;
  const labels: Record<string, string> = { ready: "Ready", not_configured: "Not configured", deletion_pending: "Deletion pending", unavailable: "Unavailable", unsupported: "Unsupported" };
  if (stateBadge) { stateBadge.textContent = labels[status.state] ?? "Unavailable"; stateBadge.className = `state state-${status.state}`; }
  if (recipient) {
    recipient.textContent = status.publicRecipient ?? (status.state === "not_configured" ? "Create a hardware-backed identity to begin." : "Identity unavailable. Use recovery; no fallback key will be created.");
    recipient.classList.toggle("empty", !status.publicRecipient);
  }
  if (copyRecipient) copyRecipient.hidden = !status.publicRecipient;
  if (createIdentity) createIdentity.hidden = status.state !== "not_configured";
  renderControlAvailability();
  renderDesktops(status.pairedDesktops);
}

function renderDesktops(desktops: PairedDesktopSummary[]): void {
  if (desktopCount) desktopCount.textContent = String(desktops.length);
  if (!desktopList) return;
  desktopList.replaceChildren();
  if (desktops.length === 0) { const empty = document.createElement("p"); empty.className = "empty"; empty.textContent = "No paired desktops."; desktopList.append(empty); return; }
  desktops.forEach((desktop) => {
    const row = document.createElement("article"); row.className = "desktop";
    const text = document.createElement("div");
    const label = document.createElement("h3"); label.textContent = desktop.displayLabel || "Unnamed desktop";
    const warning = document.createElement("span"); warning.textContent = "Untrusted display label"; warning.className = "hint";
    const fingerprint = document.createElement("code"); fingerprint.textContent = shortFingerprint(desktop.transcriptFingerprint);
    text.append(label, warning, fingerprint);
    const revoke = document.createElement("button"); revoke.className = "danger compact"; revoke.textContent = desktop.deletionPending ? "Finish cleanup" : "Revoke"; revoke.disabled = isBusy();
    revoke.addEventListener("click", () => void revokeDesktop(desktop.handle));
    row.append(text, revoke); desktopList.append(row);
  });
}

async function refreshIdentity(): Promise<void> { renderIdentity(await invoke<IdentityStatusReport>("plugin:phone-identity|identity_status")); }

async function refreshRuntime(): Promise<void> {
  if (!platform) return;
  if (platform === "android") return reader.refresh();
  const read = ++legacyRead;
  const status = await readWifiStatus();
  if (read === legacyRead) renderWifiAutoListen(status);
}

function refreshVisible(): void {
  if (document.visibilityState === "visible") {
    void refreshRuntime().catch(runtimeUnavailable);
  }
}

function runtimeUnavailable(): void {
  wifiAutoListenStatus = null;
  setText("wifi-status", "Wi-Fi status unavailable.");
  const requests = byId("wifi-requests");
  if (requests) requests.hidden = true;
  renderControlAvailability();
}

function pairingTransport(command: string): string | null {
  return command === "pair_phone_usb" ? "USB" : command === "pair_phone_wifi" ? "Wi-Fi" : null;
}

function renderPairingLoading(command: string | null): void {
  productButtons.forEach((button) => {
    if (!pairingTransport(button.dataset.productAction ?? "")) return;
    const loading = button.dataset.productAction === command;
    button.classList.toggle("is-pairing", loading);
    button.setAttribute("aria-busy", String(loading));
  });
}

async function runProduct(command: string): Promise<void> {
  if (isBusy()) return;
  setBusy(true);
  const transport = pairingTransport(command);
  renderPairingLoading(transport ? command : null);
  if (operationResult) operationResult.textContent = transport
    ? (transport === "Wi-Fi"
      ? "Keep this app visible and start Wi-Fi setup on your computer."
      : "Connecting to the computer's Developer USB setup session…")
    : "Waiting for the native phone flow…";
  try {
    if (command.startsWith("pair")) {
      const report = await invoke<PhonePairingReport>(`plugin:phone-identity|${command}`);
      if (operationResult) operationResult.textContent = report.paired ? `Paired. Transcript ${report.transcriptFingerprint ?? "verified"}.` : `Pairing stopped: ${report.errorCategory ?? "not completed"}.`;
    } else {
      const report = await invoke<PhoneUnwrapReport>(`plugin:phone-identity|${command}`);
      if (operationResult) {
        operationResult.textContent = report.authenticated && report.responseDisplayed
          ? `Response shown for ${report.requestFingerprint ?? "this request"}. Confirm completion on your computer.`
          : `Approval stopped: ${report.errorCategory ?? "not completed"}.`;
      }
    }
  } catch { if (operationResult) operationResult.textContent = "Native operation unavailable."; }
  finally { renderPairingLoading(null); setBusy(false); await Promise.all([refreshIdentity(), refreshRuntime()]).catch(() => undefined); }
}

async function revokeDesktop(handle: string): Promise<void> {
  if (isBusy()) return; setBusy(true);
  try {
    const report = await invoke<LifecycleReport>("plugin:phone-identity|revoke_pairing", { handle });
    if (operationResult) operationResult.textContent = report.completed ? "Desktop revoked. Old ciphertext may need recovery and re-encryption." : `Revocation stopped: ${report.errorCategory ?? "not completed"}.`;
  } finally { setBusy(false); await refreshIdentity().catch(() => undefined); }
}

async function toggleWifiAutoListen(): Promise<void> {
  if (operationBusy || !wifiAutoListenStatus) return;
  const enabled = !wifiAutoListenStatus.enabled;
  setBusy(true);
  try {
    const result = await setWifiAutoListen(enabled);
    setText("operation-result", result.enabled === enabled ? "" : "Could not change Wi-Fi auto-listen.");
  } catch {
    setText("operation-result", "Could not change Wi-Fi auto-listen.");
  } finally {
    await refreshRuntime().catch(runtimeUnavailable);
    setBusy(false);
  }
}

productButtons.forEach((button) => {
  if (pairingTransport(button.dataset.productAction ?? "")) {
    button.classList.add("pairing-action");
    button.setAttribute("aria-busy", "false");
    const spinner = document.createElement("span");
    spinner.className = "pairing-spinner";
    spinner.setAttribute("aria-hidden", "true");
    button.append(spinner);
  }
  button.addEventListener("click", () => {
    const action = button.dataset.productAction;
    if (action) void runProduct(action);
  });
});
wifiAutoListenButton?.addEventListener("click", () => { void toggleWifiAutoListen(); });
createIdentity?.addEventListener("click", async () => { if (isBusy()) return; setBusy(true); try { renderIdentity(await invoke<IdentityStatusReport>("plugin:phone-identity|provision_identity")); } finally { setBusy(false); } });
copyRecipient?.addEventListener("click", () => { if (currentStatus?.publicRecipient) void navigator.clipboard.writeText(currentStatus.publicRecipient); });
deleteIdentity?.addEventListener("click", async () => {
  if (isBusy()) return; setBusy(true);
  try { const report = await invoke<LifecycleReport>("plugin:phone-identity|delete_identity"); if (operationResult) operationResult.textContent = report.completed ? "Identity deleted. Recover old ciphertext through an independent recipient." : `Deletion stopped: ${report.errorCategory ?? "not completed"}.`; }
  finally { setBusy(false); await refreshIdentity().catch(() => undefined); }
});
doctorButtons.forEach((button) => button.addEventListener("click", async () => {
  const command = button.dataset.doctor; if (!command || isBusy()) return; setBusy(true);
  try { const report = await invoke<Record<string, unknown>>(`plugin:phone-identity|${command}`); if (doctorReport) doctorReport.textContent = JSON.stringify(report, null, 2); }
  catch { if (doctorReport) doctorReport.textContent = "Diagnostic unavailable."; } finally { setBusy(false); }
}));

renderControlAvailability();
document.addEventListener("visibilitychange", refreshVisible);
window.addEventListener("focus", refreshVisible);

invoke<ProjectStatus>("project_status").then((project) => {
  platform = project.platform;
  if (platform === "android") {
    void reader.listen(refreshVisible).then((listener) => {
      window.addEventListener("pagehide", (event) => {
        if (!event.persisted) void listener.unregister().catch(() => undefined);
      });
      refreshVisible();
    }).catch(refreshVisible);
  }
  // Reconcile after lost events. iOS still exposes the original polling interface.
  window.setInterval(refreshVisible, platform === "android" ? 5000 : 1000);
  refreshVisible();
  if (project.platform === "ios") {
    if (securitySummary) securitySummary.textContent = "Your long-term identity stays in Secure Enclave. Every file-key unwrap needs fresh Face ID or Touch ID verification.";
    if (transportCopy) transportCopy.textContent = "QR and Wi-Fi are available while this app is in the foreground. Developer USB is Android-only; every unwrap still needs fresh Face ID or Touch ID verification.";
    if (createIdentity) createIdentity.textContent = "Create Secure Enclave identity";
    if (pairUsb) pairUsb.hidden = true;
    const order = byId("usb-order");
    if (order) order.hidden = true;
  } else if (transportCopy) {
    transportCopy.textContent = "Developer USB unwrap opens this app automatically. Wi-Fi discovery and listeners are available only while this app is in the foreground; every unwrap still needs a fresh phone biometric.";
  }
  if (doctor) doctor.hidden = !project.doctorEnabled;
  renderControlAvailability();
  if (buildStatus) buildStatus.textContent = `Experimental protocol v${project.protocolVersion} · ${project.keyBackend} · Wi-Fi ${project.wifiTransport} · BLE ${project.bleTransport}`;
}).catch(() => setText("wifi-status", "Phone platform unavailable."));
void refreshIdentity().catch(() => renderIdentity({ state: "unavailable", publicRecipient: null, pairedDesktops: [], recoveryRequired: true, errorCategory: "bridge_unavailable" }));
