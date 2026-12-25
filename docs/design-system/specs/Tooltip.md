---
kind: component
id: Tooltip
story: Overlays/Tooltip
---

# Tooltip

Names an icon, or gives one tip the first time (coach tip).

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| content | string | required | Up to 80 characters |
| shortcut | string | none | Shown as a key |
| kind | name, coach | name | coach stays until "Got it" |
| side | top, bottom, start, end | top | Turns round without room |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Open on hover after 500 ms, on focus at once. | test |
| Must | Stay open while the pointer is on the tooltip itself. | test |
| Must not | Hold anything needed to finish the task. | review |
| Must | Show a coach tip once per person, one at a time. | test |

## Not allowed

- a link or button inside kind name

## Keys

| Key | What it does |
|---|---|
| Tab | Opens on focus |
| Escape | Closes, focus stays |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | Name with key, coach | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Sides | Four sides with the arrow | `vrt-light` |
| HoverAndFocus | Behaviour | none, behaviour only |
| CoachOnce | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| HoverAndFocus | Tab to the button, Escape | aria-describedby points to the text; gone after Escape |
| CoachOnce | Click "Got it", load again | Tip does not come back |
