---
kind: component
id: IconButton
story: Actions/IconButton
---

# IconButton

A button with only a picture, where the meaning is well known.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| icon | IconName | required | - |
| label | string | required | Read aloud and shown as tooltip |
| size | md, lg | md | 44 or 52 |
| filled | boolean | false | - |
| pressed | boolean | none | Only for on and off buttons |
| count | number | none | Badge; 9+ from ten |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Have a label that names the action. | axe |
| Must | Show the label as a tooltip on hover and on focus. | test |
| Must | Put the count in the label too: "Notifications, 3 new". | test |
| Should not | Use an icon alone for an action people meet for the first time. | review |

## Not allowed

- count together with pressed
- count of 0 (hide the badge)

## Keys

| Key | What it does |
|---|---|
| Enter, Space | Runs onClick |
| Tab | Reaches the button, tooltip opens |
| Escape | Closes the tooltip |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | All states in a grid | `vrt-light`, `vrt-dark`, `vrt-contrast` |
| Badge | 1, 9, 9+ | `vrt-light`, `vrt-dark` |
| Tooltip | Behaviour | none, behaviour only |
| Toggle | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Tooltip | Tab to the button, press Escape | Tooltip appears with the label, then closes; focus stays |
| Toggle | Click twice | aria-pressed goes true, then false |
