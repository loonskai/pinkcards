---
kind: component
id: Banner
story: Feedback/Banner
---

# Banner

A message that stays in the page while the problem lasts.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| kind | error, info, neutral | required | - |
| children | text | required | - |
| action | { label, onClick } | none | - |
| onHide | () => void | none | Only for neutral |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Go away by itself when the problem is fixed. | test |
| Must not | Be used for something that is already over. Use Toast. | review |

## Not allowed

- kind error with onHide
- more than one banner of the same kind

## Keys

| Key | What it does |
|---|---|
| Tab | Action, then Hide |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | All three | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-contrast` |
| GoesAway | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| GoesAway | Change connected to true | Banner gone; focus is not lost |
