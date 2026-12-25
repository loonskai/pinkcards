---
kind: component
id: Nudge
story: Extension/Nudge
---

# Nudge

On any web page: offers a word you are learning for one you just typed.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| from | string | required | What was typed |
| to | { word, level } | required | A word being learned |
| open | boolean | false | Corners only when closed |
| onUse, onLater | () => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Live in a shadow root, so the page’s styles cannot reach it. | test |
| Must | Keep the text exactly as typed until Use is pressed. | test |
| Must not | Take focus while the person is typing. | test |
| Must | Be 252 wide with 8 px corners. | review |

## Not allowed

- open without corners on the word

## Keys

| Key | What it does |
|---|---|
| Tab | From the text into the card |
| Enter, Space | On Use, swaps the word |
| Escape | Closes; focus back in the text |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Closed | Corners on Latin, Japanese, Arabic | `vrt-light`, `vrt-dark` |
| Open | Card below the word | `vrt-light`, `vrt-dark`, `vrt-rtl` |
| UseTheWord | Behaviour | none, behaviour only |
| PageStyles | On a page with loud CSS | `vrt-light` |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| UseTheWord | Click Use | Text says "stunned"; cursor after the word; Ctrl Z brings back the old text |
