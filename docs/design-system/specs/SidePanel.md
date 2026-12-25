---
kind: component
id: SidePanel
story: Overlays/SidePanel
---

# SidePanel

Look at one card without leaving the list.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| open | boolean | required | - |
| title | string | required | - |
| position | { index, total } | none | "3 of 26" |
| onMove | (-1 or 1) => void | none | - |
| dirty | boolean | false | Unsaved change |
| onClose | () => void | required | - |
| width | 440 | 440 | Full screen under 640 |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Ask Save, Keep editing or Discard inside the panel when dirty. | test |
| Must | Give focus back to the row it came from. | test |
| Must not | Open a Dialog about unsaved changes. | lint |

## Not allowed

- onMove without position

## Keys

| Key | What it does |
|---|---|
| Escape | Closes, or asks when dirty |
| Arrow up, Arrow down | Previous and next card, when not in a field |
| Tab | Stays inside |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Card | A card open | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| Unsaved | The question at the bottom | `vrt-light`, `vrt-dark` |
| CloseWithChange | Behaviour | none, behaviour only |
| MoveThrough | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| CloseWithChange | Edit, Escape, click Keep editing | Question appears; panel stays; typed text is still there |
| MoveThrough | Click Next at 26 of 26 | Next is blocked; title did not change |
