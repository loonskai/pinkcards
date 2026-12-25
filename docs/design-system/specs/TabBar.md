---
kind: component
id: TabBar
story: Navigation/TabBar
---

# TabBar

Main navigation on a phone.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| active | today, review, add, cards, settings | required | - |
| due | number | 0 | Dot on Review |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Have 5 items at most, each at least 44 by 52. | test |
| Must | Hide while the keyboard is open and during a review. | test |
| Must | Always show the words. | review |

## Not allowed

- more than 5 items

## Keys

| Key | What it does |
|---|---|
| Tab | Through the items |
| Enter | Opens the page |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Phone | Today active | `vrt-dark`, `vrt-phone`, `vrt-rtl`, `vrt-contrast` |
| LongText | German | `vrt-phone` |
| GoTo | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| GoTo | Tap Cards | aria-current moves to Cards; only one item has it |
