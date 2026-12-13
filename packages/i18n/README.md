# @paigares/i18n

The UI text of Paigares in German and English. Paraglide JS 3.5.1 compiles `messages/{de,en}.json`
into typed message functions; the glossary check keeps both languages to one term per concept.

```ts
import { m } from '@paigares/i18n/messages';
import { getLocale, setLocale } from '@paigares/i18n/runtime';

m.library_empty_title(); // "Noch keine Kurse" or "No courses yet"
m.review_count({ count: 7 }); // "7 Lesarten prüfen"
m.action_course_create({}, { locale: 'de' }); // "Kurs anlegen"
```

## Files

| Path                                   | Contents                                                                                                                                                                                         |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `messages/de.json`, `messages/en.json` | The messages in the inlang message format: plain strings, `{input}` placeholders, plurals as complex messages. Keys are `snake_case`, grouped by prefix (`action_`, `library_`, `status_` ...).  |
| `glossary.json`                        | One term per concept, from the plan (Oberfläche: Begriffe, Tonfall) and ux-design §9. `terms` name the words to avoid and where a term may appear; `rules` hold the banned words and characters. |
| `project.inlang/settings.json`         | Locales and the storage plugin. The plugin is loaded from `node_modules`, so compiling needs no network.                                                                                         |
| `scripts/compile.mjs`                  | Writes `paraglide/` (git-ignored). Runs on `pnpm install`, `pnpm build`, and with `--watch` in `pnpm dev`.                                                                                       |
| `scripts/check-i18n.mjs`               | The check behind `pnpm i18n:check`.                                                                                                                                                              |

## Which language

An explicit choice of the person, then the system languages (`navigator.languages`), then English
for systems in neither language. The choice is the custom strategy `custom-choice`, which the UI
defines at startup (`packages/ui/src/lib/locale.ts`, stored under `paigares.locale`). Paraglide's
own `localStorage` strategy is not used: it would store the detected system language on the first
start and stop following the system afterwards.

## The check

`pnpm i18n:check` fails (exit 1) when:

- a key is missing in one language, a message is empty, or the two languages use different inputs;
- a message uses a word the glossary says to avoid, for example `Wiederherstellen` for redo
  (Wiederholen), `Einfügen` for the + button (Hinzufügen), or `Termin` anywhere;
- a term appears outside its place: `Wiederherstellen` only for the trash and page versions,
  `Einfügen` only for paste, `Wiederholen` only for redo;
- a style rule breaks: exclamation marks, `Bitte`, `Sie`, middle dots, em dashes, `...` instead of
  `…`, straight quotes, banned marketing words, or a button that only says OK, Ja or Submit.

## Adding a message

1. Add the key to both `messages/de.json` and `messages/en.json`. Write German first; it runs about
   30 % longer. Buttons are verb and object: `PDF exportieren`, `Export PDF`.
2. Run `pnpm i18n:check` and `pnpm --filter @paigares/i18n build`.
3. Use it as `m.<key>()`; the function and its inputs are typed.
