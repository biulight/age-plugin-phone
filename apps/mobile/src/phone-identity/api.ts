import { invoke } from "@tauri-apps/api/core";

export interface ProjectStatus {
  platform: "android" | "ios";
  stage: string;
  protocolVersion: number;
  wifiTransport: string;
  bleTransport: string;
  keyBackend: string;
  debugBuild: boolean;
  doctorEnabled: boolean;
}
export interface PairedDesktopSummary { handle: string; displayLabel: string; transcriptFingerprint: string; deletionPending: boolean; }
export interface IdentityStatusReport {
  state: "ready" | "not_configured" | "deletion_pending" | "unavailable" | "unsupported";
  publicRecipient: string | null; pairedDesktops: PairedDesktopSummary[];
  recoveryRequired: boolean; errorCategory: string | null;
}
export interface PhonePairingReport { paired: boolean; transcriptFingerprint: string | null; errorCategory: string | null; }
export interface PhoneUnwrapReport { authenticated: boolean; responseDisplayed: boolean; requestFingerprint: string | null; errorCategory: string | null; }
export interface LifecycleReport { completed: boolean; state: string; errorCategory: string | null; }

export type PairTheme = "light" | "dark";
export type PairMethod = "pair_phone_wifi" | "pair_phone_usb" | "pair_phone";
export type Diagnostic = "doctor_capabilities" | "doctor_identity_custody" | "doctor_pairing_storage"
  | "doctor_create_probe" | "doctor_run_agreement" | "doctor_cleanup";

const plugin = "plugin:phone-identity|";

export const phone = {
  project: () => invoke<ProjectStatus>("project_status"),
  identity: () => invoke<IdentityStatusReport>(plugin + "identity_status"),
  create: () => invoke<IdentityStatusReport>(plugin + "provision_identity"),
  pair: (method: PairMethod, attemptId: string, theme: PairTheme) =>
    invoke<PhonePairingReport>(plugin + method, method === "pair_phone" ? { theme } : { attemptId, theme }),
  cancelPairing: (attemptId: string) => invoke<boolean>(plugin + "cancel_pairing", { attemptId }),
  scan: () => invoke<PhoneUnwrapReport>(plugin + "unwrap_phone"),
  revoke: (handle: string) => invoke<LifecycleReport>(plugin + "revoke_pairing", { handle }),
  deleteIdentity: () => invoke<LifecycleReport>(plugin + "delete_identity"),
  diagnose: (command: Diagnostic) => invoke<Record<string, unknown>>(plugin + command),
};
