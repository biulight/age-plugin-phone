import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import i18n, { type Locale, type Message, type Preference } from "./i18n";

type LanguageReport = { preference: Preference; resolved: Locale };

// The native preference also applies when a USB request starts the app before React loads.
export function useLanguage() {
  // react-i18next replaces the view wrapper on language changes. Use the
  // stable instance for writes so a render cannot invalidate its own request.
  const { i18n: view } = useTranslation();
  const [preference, setPreference] = useState<Preference>("system");
  const [error, setError] = useState<Message>();
  const [saving, setSaving] = useState(false);
  const generation = useRef(0);
  const writing = useRef(false);

  const sync = useCallback(async (choice?: Preference) => {
    if (writing.current) return;
    const token = ++generation.current;
    if (choice) {
      writing.current = true;
      setSaving(true);
    }
    try {
      const result = await invoke<LanguageReport>("plugin:phone-identity|presentation_language",
        { preference: choice ?? null });
      if (token !== generation.current) return;
      if (result.resolved !== i18n.language) await i18n.changeLanguage(result.resolved);
      if (token !== generation.current) return;
      setPreference(result.preference);
      setError(undefined);
    } catch {
      if (token === generation.current) setError(choice ? "languageError" : "languageReadError");
    } finally {
      if (choice) {
        writing.current = false;
        setSaving(false);
      }
    }
  }, []);

  useEffect(() => {
    const refresh = () => { if (!document.hidden) void sync(); };
    void sync();
    window.addEventListener("languagechange", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      generation.current++;
      window.removeEventListener("languagechange", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [sync]);
  useEffect(() => {
    document.documentElement.lang = view.language;
  }, [view.language]);

  return { preference, saving, error, sync };
}

export type LanguageSettings = ReturnType<typeof useLanguage>;
