---
kind: component
id: TopBar
story: Navigation/TopBar
---

# TopBar

Search, theme, notifications and account, the same on every page.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| search | boolean | true | Hidden during a review |
| unread | number | 0 | - |
| user | { name, picture? } | required | First letter without a picture |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Keep the order search, theme, bell, account in every language (mirrored in right to left). | review |
| Must | Say the number of new messages in the name of the bell. | test |

## Not allowed

- TopBar on the review screen

## Keys

| Key | What it does |
|---|---|
| / | Goes to search |
| Tab | Search, theme, bell, account |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Default | 3 unread | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| OpenTheme | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| OpenTheme | Open the theme menu, pick Dark | data-theme on the page is dark; choice is still there after loading again |
