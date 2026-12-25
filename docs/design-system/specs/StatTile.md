---
kind: component
id: StatTile
story: Data/StatTile
---

# StatTile

One number with its meaning.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| label | string | required | - |
| value | number | required | Shown with Intl.NumberFormat |
| unit | percent, minutes | none | - |
| note | string | none | Compare with something |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Format numbers for the app language: 1,284 or 1 284. | test |
| Must | Show "Not enough reviews yet" instead of 0 % for new people. | test |
| Should not | Colour a number red. | review |

## Not allowed

- value 0 with unit percent and no reviews

## Keys

| Key | What it does |
|---|---|
| none | It is text |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | Number, percent, not enough | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-compact` |
| Formats | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Formats | locale en-GB, then pl-PL | "1,284", then "1284" as Intl writes it for Polish |
