---
kind: component
id: AnswerField
story: Learning/AnswerField
---

# AnswerField

Type or say the missing word.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| value / onChange | string / fn | required | - |
| onCheck | (value) => void | required | - |
| lang | code | required | Decides the letter row |
| mic | off, ready, listening, blocked | ready | - |
| letters | string[] | from lang | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Turn off autocorrect, autocomplete, capital letters and spelling marks. | test |
| Must | Take focus when a new card appears. | test |
| Must | Put the letter in at the cursor and keep focus. | test |
| Must not | Check while the person is still choosing letters in a Japanese or Chinese keyboard. | test |

## Not allowed

- mic listening with typed text (typing stops listening)

## Keys

| Key | What it does |
|---|---|
| Enter | Checks the answer; ignored while composing letters |
| Tab | Letters, microphone, Check |
| Escape | Stops listening |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Ready, listening, blocked | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-contrast` |
| Letters | French, Polish, Arabic | `vrt-light`, `vrt-rtl` |
| TypeAndCheck | Behaviour | none, behaviour only |
| InsertLetter | Behaviour | none, behaviour only |
| Composing | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| TypeAndCheck | Type "bouleversé", Enter | onCheck called once with it |
| InsertLetter | Type "ce", move before "e", click ç | Value "cçe"; focus in the field |
| Composing | Enter during composition | onCheck not called |
