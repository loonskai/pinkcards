---
kind: component
id: RatingBar
story: Learning/RatingBar
---

# RatingBar

How well did you know it? Decides when the card comes back.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| intervals | { again, hard, good, easy } | required | From the scheduler |
| suggested | rating | none | From the answer; gets focus |
| onRate | (rating) => void | required | - |
| onUndo | () => void | none | For the last card |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Give all four the same look. No red Again, no green Easy. | review |
| Must | Work with keys 1 to 4, except while typing. | test |
| Must | Offer Undo until the next rating. | test |
| Must | Ignore a second press on the same card. | test |

## Not allowed

- onUndo on the first card

## Keys

| Key | What it does |
|---|---|
| 1, 2, 3, 4 | Again, Hard, Good, Easy |
| Enter | Takes the suggested one |
| Ctrl Z | Undoes the last rating |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Default, hover, pressed, focus | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Phone | 72 high | `vrt-dark`, `vrt-phone` |
| KeysOneToFour | Behaviour | none, behaviour only |
| DoublePress | Behaviour | none, behaviour only |
| Undo | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| KeysOneToFour | Press 3 | onRate called with "good" |
| DoublePress | Press 3 twice quickly | onRate called once |
| Undo | Rate, Ctrl Z | onUndo called; the same card is back, answer still shown |
