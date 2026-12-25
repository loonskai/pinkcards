---
kind: component
id: WeekStrip
story: Learning/WeekStrip
---

# WeekStrip

Your week without pressure: reviewed, word added, or a day off.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| days | { date, state }[] | required | 7; state: reviewed, word, off, none |
| today | date | required | Pass it in; never read the clock inside |
| weekStart | 0 to 6 | from locale | Monday in Poland, Sunday in the US |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Give each day a full name: "Wednesday, word added". | test |
| Must | Start the week as the locale does. | test |
| Must not | Show red or "lost" for a missed day. | review |

## Not allowed

- state none on today after a review

## Keys

| Key | What it does |
|---|---|
| none | It is a list of text |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Week | All states | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| WeekStart | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| WeekStart | en-US, then pl-PL | First day is Sunday, then Monday |
