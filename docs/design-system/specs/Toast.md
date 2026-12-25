---
kind: component
id: Toast
story: Feedback/Toast
---

# Toast

Says what just happened, in a corner, without stopping you.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| kind | success, info, warning, error | required | - |
| title | string | required | What happened |
| text | string | none | What to do |
| action | { label, onClick } | none | At most one |
| duration | number of ms, or "stay" | 6000 | error always stays |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Use role status for success, info and warning, role alert for error. | test |
| Must | Stop the timer while the pointer or focus is on it. | test |
| Must | Stay until closed when it is an error or has Undo as the only way back. | test |
| Must not | Show more than 3 at once; the oldest leaves. | test |
| Should not | Confirm things you can already see on screen. | review |

## Not allowed

- kind error with a duration
- two actions

## Keys

| Key | What it does |
|---|---|
| Tab | Reaches the action, then Close |
| Escape | Closes the toast that has focus |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | All four | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Stack | Three on top of each other | `vrt-light`, `vrt-phone` |
| LeavesByItself | Behaviour | none, behaviour only |
| PausesOnHover | Behaviour | none, behaviour only |
| ErrorStays | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| LeavesByItself | With duration 100, wait | Toast gone |
| PausesOnHover | With duration 300: hover, wait 600 ms, leave, wait again | Still there, then gone |
| ErrorStays | With duration 100, wait 500 ms | role alert still there; Close removes it |
