---
kind: component
id: PlayButton
story: Actions/PlayButton
---

# PlayButton

The big round start on Today. The only button of this size.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| label | string | required | Include card count and minutes |
| onClick | () => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Appear once, on Today only. | review |
| Must | Be replaced by EmptyState when no cards are due. | test |

## Not allowed

- PlayButton and a primary Button in the same card

## Keys

| Key | What it does |
|---|---|
| Enter, Space | Starts the review |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Default, hover, focus | `vrt-light`, `vrt-dark` |
| Start | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Start | Press Enter | onClick called once; name contains "24 cards" |
