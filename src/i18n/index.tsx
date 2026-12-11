import { createContext, useCallback, useContext, type ReactNode } from "react";
import vi from "./vi.json";
import en from "./en.json";
import type { Lang } from "../api";

const dicts: Record<Lang, Record<string, string>> = { vi, en };
const warned = new Set<string>();

export type T = (key: string, vars?: Record<string, string>) => string;

const LangCtx = createContext<Lang>("vi");

export function I18nProvider({ lang, children }: { lang: Lang; children: ReactNode }) {
  return <LangCtx.Provider value={lang}>{children}</LangCtx.Provider>;
}

/** `t("key", { name })` → string from vi.json / en.json; a missing key returns the key. */
export function useT(): T {
  const lang = useContext(LangCtx);
  return useCallback(
    (key, vars) => {
      let s = dicts[lang][key];
      if (s === undefined) {
        if (!warned.has(key)) {
          warned.add(key);
          console.warn(`missing i18n key: ${key}`);
        }
        s = key;
      }
      return vars ? s.replace(/\{(\w+)\}/g, (_, k: string) => vars[k] ?? `{${k}}`) : s;
    },
    [lang],
  );
}
