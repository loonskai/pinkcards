---
kind: component
id: FilterChip
story: Inputs/FilterChip
---

# FilterChip

Narrow a list. Several can be on. Shows how many cards each one leaves.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| label | string | required | - |
| count | number | none | Live: how many remain |
| on | boolean | false | - |
| kind | filter, remove | filter | - |
| onChange | (on) => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Show a tick when on. | review |
| Must | Use the selected colour when on. The current app uses ink; change it. | lint |
| Must | Stay visible with count 0, blocked, so the row does not jump. | test |

## Not allowed

- on with count 0
- kind remove with a count

## Keys

| Key | What it does |
|---|---|
| Enter, Space | Turns it on or off |
| Delete, Backspace | Removes a chip of kind remove |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Off, on, hover, focus, zero, remove | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Row | Eight chips, wrapped | `vrt-light`, `vrt-phone`, `vrt-compact` |
| Toggle | Behaviour | none, behaviour only |
| ZeroIsBlocked | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Toggle | Click French, then Due | Both pressed; onChange called twice |
| ZeroIsBlocked | Click "Failed 0" | Nothing called; reason read aloud |
