---
kind: component
id: ProgressBar
story: Feedback/ProgressBar
---

# ProgressBar

How far a job is, or how much of an allowance is used.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| value | number | required | - |
| max | number | required | - |
| label | string | required | - |
| kind | job, allowance | job | Only allowance changes colour |
| valueText | string | "12 of 34" | Always written next to the bar |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Show the numbers as text beside the bar. | test |
| Must | Turn brown from 90 % and red at 100 %, for allowance only. | test |
| Should | Use a spinner instead when the job takes under 2 seconds. | review |

## Not allowed

- value above max

## Keys

| Key | What it does |
|---|---|
| none | Not reachable; it is text |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Levels | 0, 35, 92, 100 | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Updates | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Updates | value 12, then 34 of 34 | aria-valuenow is 34, text "34 of 34" |
