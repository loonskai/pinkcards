---
kind: component
id: SourceRow
story: Data/SourceRow
---

# SourceRow

A place words come from, with its state and one action.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| source | { name, logo, words, lastSync } | required | - |
| status | StatusPill status | required | Decides the action |
| onAction | () => Promise | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Have one action, chosen by status: Sync, Fix, Resume, Set up. | test |
| Must | Show progress in the same row while syncing. | test |

## Not allowed

- two actions in a row (the rest goes to the source page)

## Keys

| Key | What it does |
|---|---|
| Tab | Row link, then its action |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | All six statuses | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| SyncFails | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| SyncFails | Click Sync, request fails | Pill: Syncing, then Connection lost; action is "Fix" |
