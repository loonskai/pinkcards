---
kind: component
id: Breadcrumb
story: Navigation/Breadcrumb
---

# Breadcrumb

Where you are in Settings, with a quick switch to a neighbour.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| items | { label, href }[] | required | - |
| siblings | { label, href }[] | none | Turns the last item into a menu |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Show the current place last, with aria-current. | axe |
| Should | Shorten the middle first on a phone. | review |

## Not allowed

- Breadcrumb with one item

## Keys

| Key | What it does |
|---|---|
| Tab | Links, then the switch |
| Enter, Arrow down | Opens the switch |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Default | Three levels | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| SwitchSource | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| SwitchSource | Open, pick Readwise | Goes to Readwise; the last item says "Readwise" |
