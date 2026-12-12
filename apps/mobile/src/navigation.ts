import { useEffect, useRef } from "react";
import { onBackButtonPress } from "@tauri-apps/api/app";
import type { PairMethod } from "./phone-identity/api";

export type Tab = "home" | "devices" | "settings";
export type Screen = Tab | "how" | "create" | "created" | "recovery" | "identity" | "address"
  | "export" | "language" | "theme" | "about" | "add" | { detail: string } | { pair: PairMethod };

export interface Navigation {
  open: (screen: Screen) => void;
  reset: (screen: Tab) => void;
  back: () => void;
}

// Leave the root screen to the OS. Keep screen state and device handles out of URL history.
export function useAndroidBack(enabled: boolean, back: () => void) {
  const current = useRef(back);
  current.current = back;
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    const listener = onBackButtonPress(() => { if (!disposed) current.current(); });
    void listener.catch(() => {});
    return () => {
      disposed = true;
      void listener.then(handle => handle.unregister()).catch(() => {});
    };
  }, [enabled]);
}
