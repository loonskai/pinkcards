---
kind: component
id: BottomSheet
story: Overlays/BottomSheet
---

# BottomSheet

The phone version of a menu, a filter list or a side panel.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| open | boolean | required | - |
| title | string | required | - |
| action | { label, onClick } | none | Full width, at the bottom |
| onReset | () => void | none | - |
| onClose | () => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Have a visible way to close besides dragging. | test |
| Must | Update the number in the button live: "Show 58 cards". | test |
| Must | Keep 16 px plus the safe area below the button. | review |

## Not allowed

- BottomSheet on screens wider than 640 (use SidePanel or Menu)

## Keys

| Key | What it does |
|---|---|
| Escape | Closes, focus goes back |
| Tab | Stays inside |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Filter | On phone, light, dark and right to left | `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| LiveCount | Behaviour | none, behaviour only |
| TapOutside | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| LiveCount | Tap Zotero | Button says "Show 9 cards" |
| TapOutside | Tap the dark area | onClose called once |
