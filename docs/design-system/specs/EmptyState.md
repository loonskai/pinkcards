---
kind: component
id: EmptyState
story: Feedback/EmptyState
---

# EmptyState

What to do when there is nothing yet, or nothing left.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| title | string | required | - |
| text | string | required | One sentence |
| action | { label, onClick } | required | Exactly one |
| pose | WalrusPose | none | - |
| preview | ReactNode | none | A pale example of what will be here |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Offer exactly one next step. | test |
| Must | Say "nothing matches" and offer Clear filters when a filter is the reason. | test |
| Should not | Use the walrus when something failed. | review |

## Not allowed

- pose together with preview

## Keys

| Key | What it does |
|---|---|
| Tab | The action |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | New, done, nothing matches | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| ClearFilters | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| ClearFilters | Click Clear filters | onClick called; focus moves to the list |
