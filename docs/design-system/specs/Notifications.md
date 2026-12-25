---
kind: component
id: Notifications
story: Navigation/Notifications
---

# Notifications

The list behind the bell: what happened while you were away.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| items | { id, kind, title, time, read, href }[] | required | - |
| onRead | (ids) => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Write "New" on unread ones; tint alone is not enough. | test |
| Must | Lead to the place where the problem can be fixed. | review |
| Should | Join repeats: "3 syncs finished". | review |

## Not allowed

- an unread item without a link

## Keys

| Key | What it does |
|---|---|
| Escape | Closes, focus back on the bell |
| Tab | Through the items |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| List | Two unread, three read | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| Empty | Nothing new | `vrt-light`, `vrt-dark` |
| MarkAll | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| MarkAll | Click "Mark all read" | No "New" left; badge gone; onRead got every id |
