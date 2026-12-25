---
kind: component
id: ClozeSentence
story: Learning/ClozeSentence
---

# ClozeSentence

The sentence with a gap. The heart of a review.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| before, after | string | required | Text around the gap |
| answer | string | required | Never in the page before the answer |
| lang | BCP 47 code | required | fr, ja, ar |
| revealed | boolean | false | - |
| translation | string | none | Only after the answer |
| hint | string | none | First letter |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Keep the answer out of the page, the title and the network reply shown to tests until revealed. | test |
| Must | Set lang and dir from the word’s language. | test |
| Must | Have a gap of fixed width, so it does not give away the length. | test |
| Must not | Move the sentence when the answer appears. | test |

## Not allowed

- translation before revealed
- hint after revealed

## Keys

| Key | What it does |
|---|---|
| none | It is text; the keys belong to AnswerField |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Question | French | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-contrast` |
| Revealed | With translation | `vrt-light`, `vrt-dark` |
| Scripts | Japanese and Arabic | `vrt-light`, `vrt-rtl` |
| AnswerIsHidden | Behaviour | none, behaviour only |
| NoJump | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| AnswerIsHidden | Look for "bouleversé" in the HTML | Not found; gap is read as "blank" |
| NoJump | Reveal | Top of the sentence is at the same place, to 1 px |
