---
kind: component
id: AnswerDiff
story: Learning/AnswerDiff
---

# AnswerDiff

Shows your answer letter by letter, kindly.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| given | string | required | - |
| expected | string | required | - |
| result | right, almost, wrong | required | almost: accent, capital or one letter |
| onDispute | () => void | none | "My answer fits too" |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Say the result in words, and read the right answer aloud. | test |
| Must | Mark wrong letters with a line through, missing ones with a line under. | review |
| Must not | Use red alone, or a sad walrus. | review |

## Not allowed

- onDispute with result right

## Keys

| Key | What it does |
|---|---|
| Tab | "My answer fits too" |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Results | Right, almost, wrong | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Announces | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Announces | result almost | Status says "Almost. The word is bouleversé" |
