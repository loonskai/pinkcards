---
kind: component
id: StatusPill
story: Feedback/StatusPill
---

# StatusPill

One word about the state of a source or a job.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| status | synced, syncing, lost, look, paused, none | required | - |
| size | sm, lg | sm | 24 or 32 |
| detail | string | none | Only for syncing: "12 of 34" |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Always have the word. Colour and icon alone are not enough. | review |
| Must not | Be clickable. Put a button next to it. | review |
| Should | Say changes aloud once, politely, not for every step. | test |

## Not allowed

- detail with any status other than syncing

## Keys

| Key | What it does |
|---|---|
| none | Not reachable; it is text |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| All | Six states, two sizes | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Announces | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Announces | syncing, then synced | Status region says "Zotero synced" once |
