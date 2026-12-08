## Why

Markion has no Vietnamese interface. Vietnamese users can write Vietnamese documents but must use menus, dialogs and preferences in another language.

## What Changes

- Add Vietnamese application UI (`vi`, Tiếng Việt) covering the main, context menu, image, table, recovery, backup/sync, code formatting, AI, shortcut and Markdown reference catalogs.
- Persist the choice as `language=vi` and accept common aliases.
- The examples gallery shows the English examples when Vietnamese is selected.

Non-goals: Vietnamese example documents or README, font fallback changes. Localization does not touch the cached-per-version Markdown, text-handle, or syntax-highlighting invariants.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-i18n`: selectable, persistent Vietnamese UI with complete catalogs and placeholder compatibility.

## Impact

`src/i18n.rs`, new `src/i18n/vi.rs`, `src/i18n/git.rs`, `src/ai_i18n.rs`, `src/code_format_i18n.rs`, `src/app/examples_gallery.rs`. No new dependencies.
