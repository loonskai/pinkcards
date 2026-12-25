---
kind: component
id: JobRow
story: Feedback/JobRow
---

# JobRow

One background job: making, approving, pushing or exporting cards.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| kind | sync, approve, push, export | required | - |
| state | waiting, running, done, partly, failed, stopped | required | - |
| done / total | number | none | - |
| error | string | none | - |
| onStop, onRetry | () => void | none | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Offer Stop while running and Try again for only the failed ones. | test |
| Must | Keep the finished part when stopped. | test |

## Not allowed

- onRetry with state done
- error with state running

## Keys

| Key | What it does |
|---|---|
| Tab | The one action in the row |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | All six states | `vrt-light`, `vrt-dark`, `vrt-compact`, `vrt-contrast` |
| Stop | Behaviour | none, behaviour only |
| RetryFailed | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Stop | Click Stop at 12 of 34 | Row says "Stopped, 12 pushed"; onStop called once |
| RetryFailed | Click "Try 3 again" | onRetry got exactly 3 ids; state is running |
