---
kind: component
id: SegmentedControl
story: Inputs/SegmentedControl
---

# SegmentedControl

Switch between 2 to 4 views of the same thing.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| options | { id, label, icon? }[] | required | 2 to 4 |
| value | id | required | - |
| label | string | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Show the chosen part in the selected colour and bold. No tick. | review |
| Must | Fit on one line at 360 px wide in German; otherwise use RadioGroup. | test |

## Not allowed

- more than 4 options
- icon in only some of the parts

## Keys

| Key | What it does |
|---|---|
| Arrow keys | Move and choose |
| Tab | Enters on the chosen part |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Sizes | 2, 3, 4 parts, one focused | `vrt-light`, `vrt-dark`, `vrt-rtl` |
| LongText | German on phone | `vrt-phone` |
| ArrowKeys | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| ArrowKeys | Tab in, Arrow right twice | Second, then third part chosen; onChange called twice |
