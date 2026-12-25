---
kind: component
id: RadioGroup
story: Inputs/RadioGroup
---

# RadioGroup

Pick exactly one of 2 to 6. Cards when the choice needs a line of explanation.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| options | { id, label, description?, blockedReason? }[] | required | 2 to 6 |
| value | id | required | One is always chosen |
| look | plain, card | plain | - |
| label | string | required | Name of the group |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Start with one option chosen. | test |
| Must | Mark the chosen card in three ways: tint, 2 px border, bold. | review |
| Should | Put the most common option first. | review |

## Not allowed

- more than 6 options (use Combobox)
- description in plain look

## Keys

| Key | What it does |
|---|---|
| Arrow keys | Move and choose the next option; wrap at the ends |
| Tab | Enters on the chosen option, then leaves the group |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Plain | Three options | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Cards | Chosen, hover, blocked | `vrt-light`, `vrt-dark`, `vrt-phone` |
| ArrowKeys | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| ArrowKeys | Tab in, Arrow down three times | Choice moves, skips the blocked card, wraps to the first |
