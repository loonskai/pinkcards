---
kind: component
id: Skeleton
story: Feedback/Skeleton
---

# Skeleton

The shape of what is coming, when loading takes over 300 ms.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| shape | text, row, card, tile | required | - |
| count | number | 1 | - |
| label | string | "Loading cards" | Read once, politely |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Wait 300 ms before showing, then stay at least 500 ms. | test |
| Must | Have the same height as the real content. | test |
| Must | Stand still when the person asked for less motion. | test |

## Not allowed

- Skeleton and a spinner in the same place

## Keys

| Key | What it does |
|---|---|
| none | Hidden from the keyboard |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Shapes | All four, animation stopped | `vrt-light`, `vrt-dark` |
| FastLoad | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| FastLoad | Data arrives after 200 ms | No skeleton was ever shown |
