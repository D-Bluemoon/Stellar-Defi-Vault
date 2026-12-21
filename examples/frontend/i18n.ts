import en from "./locales/en.json";
import es from "./locales/es.json";

export type MessageKey = keyof typeof en;

// To add a language, add its catalog here (see docs/FRONTEND_I18N.md).
const catalogs: Record<string, Record<string, string>> = { en, es };

function pickLocale(): string {
  const wanted = new URLSearchParams(location.search).get("lang") ?? navigator.language ?? "en";
  const base = wanted.toLowerCase().split("-")[0];
  return Object.hasOwn(catalogs, base) ? base : "en";
}

export const locale = pickLocale();

/** Looks up a message and fills in `{name}` arguments. Falls back to English. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  const message = catalogs[locale][key] ?? en[key];
  return message.replace(/\{(\w+)\}/g, (_match, name: string) => String(values[name] ?? `{${name}}`));
}

/** Translates every element marked with data-i18n and sets the page language. */
export function translatePage(): void {
  document.documentElement.lang = locale;
  document.title = t("title");
  for (const element of document.querySelectorAll<HTMLElement>("[data-i18n]")) {
    element.textContent = t(element.dataset.i18n as MessageKey);
  }
}
