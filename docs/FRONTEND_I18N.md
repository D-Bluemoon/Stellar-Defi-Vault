# Example frontend: translations

The example frontend (`examples/frontend`) keeps every user-facing string in a
message catalog under `examples/frontend/locales/`. English (`en.json`) is the
source and Spanish (`es.json`) ships as proof that a second language works.

## How it works

- `i18n.ts` picks the language from `?lang=xx` in the URL, then from the
  browser language, and falls back to English.
- Static text in `index.html` is marked with `data-i18n="key"` and filled in by
  `translatePage()`.
- Text built in `main.ts` goes through `t("key", { name: value })`.
- Messages use ICU-style named arguments such as `{hash}`. Plural and select
  forms are not supported yet.
- A key missing from a catalog falls back to the English message.

## Add a language

1. Copy `locales/en.json` to `locales/<code>.json` (for example `fr.json`) and
   translate the values. Keep the keys and every `{argument}` unchanged.
2. Import it in `i18n.ts` and add it to `catalogs`.
3. Add a case to `e2e/tests/i18n.spec.ts` for the heading in the new language.
4. Open the page with `?lang=<code>` and check that nothing is cut off.
