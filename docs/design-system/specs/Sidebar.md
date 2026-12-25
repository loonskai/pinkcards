---
kind: component
id: Sidebar
story: Navigation/Sidebar
---

# Sidebar

Main navigation on a computer, with the state of every source.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| active | today, review, cards, settings | required | - |
| sources | Source[] | required | With status |
| usage | { used, total } | none | Free plan only |
| due | number | 0 | - |
| collapsed | boolean | false | Automatic under 1100 |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Mark the current page with aria-current, tint and bold. | test |
| Must | Show a lost source even when Sources is folded. | test |
| Must | Show the Settings list instead of Sources when active is settings. | test |

## Not allowed

- collapsed with usage text (show only the bar)

## Keys

| Key | What it does |
|---|---|
| Tab | Goes through the links |
| Enter | Opens the page |
| Enter, Space on Sources | Folds and unfolds |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Full | Today active, one source lost | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Narrow | Icons with tooltips | `vrt-light`, `vrt-dark` |
| SettingsList | Grouped settings | `vrt-light` |
| FoldSources | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| FoldSources | Fold Sources while Zotero is lost | aria-expanded false; "1 needs a look" is visible |
