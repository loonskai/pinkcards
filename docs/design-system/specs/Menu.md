---
kind: component
id: Menu
story: Overlays/Menu
---

# Menu

A short list of actions or choices that opens from a button.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| trigger | ReactElement | required | Usually IconButton |
| items | { label, icon?, key?, danger?, onSelect }[] | required | Up to 8 |
| choice | id | none | Makes it a one-choice menu |
| align | start, end | start | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Put danger last. | review |
| Must | Close after a choice and give focus back to the trigger. | test |
| Must | Turn round when there is no room below. | test |
| Must not | Contain another menu. | lint |

## Not allowed

- danger items in a one-choice menu

## Keys

| Key | What it does |
|---|---|
| Enter, Space, Arrow down | Opens and goes to the first item |
| Arrow keys | Move, wrap at the ends |
| A letter | Jumps to the item that starts with it |
| Escape, Tab | Closes; Escape gives focus back |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Actions | Open, first item active | `vrt-light`, `vrt-dark`, `vrt-contrast` |
| OneChoice | Theme menu | `vrt-light`, `vrt-dark`, `vrt-rtl` |
| Keyboard | Behaviour | none, behaviour only |
| NoRoomBelow | Trigger at the bottom edge | `vrt-light` |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Keyboard | Enter, Arrow down, "d", Enter | Delete chosen; onSelect called; menu closed; trigger has focus |
