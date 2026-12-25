---
kind: component
id: Checkbox
story: Inputs/Checkbox
---

# Checkbox

Turn on any number of things in a list. Takes effect when the form is saved.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| checked | true, false, "some" | required | - |
| label | string | required | - |
| description | string | none | Only in card look |
| look | plain, card | plain | - |
| error | string | none | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Have a hit area of 44 px high including the label. | test |
| Must not | Save at once. For that use Switch. | review |

## Not allowed

- "some" in card look
- description in plain look

## Keys

| Key | What it does |
|---|---|
| Space | Ticks or unticks |
| Tab | Next checkbox |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Off, on, some, focus, error | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Cards | One on, one off | `vrt-light`, `vrt-dark`, `vrt-phone` |
| ClickTheLabel | Behaviour | none, behaviour only |
| Parent | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| ClickTheLabel | Click the text, then press Space | onChange true, then false |
| Parent | Tick one of three children, then tick the parent | Parent shows "some", then all three are on |
