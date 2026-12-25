---
kind: component
id: SearchField
story: Inputs/SearchField
---

# SearchField

Search with filter words inside: lang:fr source:zotero.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| value | { text, filters[] } | required | - |
| onChange | (value) => void | required | Waits 200 ms after typing |
| resultCount | number | none | Read aloud politely |
| suggestions | Filter[] | [] | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Turn a known filter word into a chip after a space. | test |
| Must | Say the number of results in a status region. | test |
| Should | Focus on the / key, only when no field has focus. | test |

## Not allowed

- more than one lang filter (they join as one chip with two values)

## Keys

| Key | What it does |
|---|---|
| / | Focuses the field |
| Arrow down, Arrow up | Moves through suggestions |
| Enter | Takes the suggestion |
| Escape | Closes suggestions, then clears |
| Backspace | In an empty field, removes the last chip |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Empty, typing, two chips | `vrt-light`, `vrt-dark`, `vrt-phone` |
| Suggestions | List open, first one active | `vrt-light`, `vrt-dark` |
| TypeAFilter | Behaviour | none, behaviour only |
| RemoveWithBackspace | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| TypeAFilter | Type "lang:fr mer" | One chip "French", text "mer", onChange called once after 200 ms |
| RemoveWithBackspace | Clear the text, press Backspace | Last chip gone; focus still in the field |
