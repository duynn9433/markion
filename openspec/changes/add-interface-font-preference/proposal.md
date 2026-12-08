## Why

Menus, sidebar, outline and dialogs are fixed to the platform default font. On Linux that name resolves to a family that is often not installed, and the fallback can lack Vietnamese glyphs, which misplaces diacritics. Users cannot change it.

## What Changes

- Add an "Interface font family" preference next to the existing document font rows, persisted as `interface_font_family`.
- Apply it to the window chrome, selection toolbar and themed dialogs. Unset keeps today's behavior.

Non-goals: theme-provided interface fonts, changing the default fallback.

## Capabilities

### Modified Capabilities

- `document-typography`: the user can choose the interface font independently of document fonts.

## Impact

`src/model.rs`, `src/storage/preferences.rs`, `src/app/` font resolution and preferences panel, i18n catalogs. No new dependencies; document caches are untouched.
