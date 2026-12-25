---
kind: component
id: CardRow
story: Data/CardRow
---

# CardRow

One word card in a list, with ticks for many and Undo after deleting.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| card | { word, translation, language, source, status } | required | - |
| selectable | boolean | false | - |
| selected | boolean | false | - |
| deleted | boolean | false | Row stays with Undo |
| onOpen, onUndo | () => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Mark the word with its own lang attribute, so it is read in the right voice. | test |
| Must | Keep the row in place with Undo until the page is left. | test |
| Should | Cut the translation, never the word. | review |

## Not allowed

- deleted with selected

## Keys

| Key | What it does |
|---|---|
| Enter | Opens the card |
| Space | Ticks the row |
| Shift Space | Ticks everything up to here |
| Ctrl Z | Brings back the last deleted |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Default, hover, chosen, deleted | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Statuses | All seven card statuses | `vrt-light`, `vrt-compact` |
| LongWords | German word, Japanese word | `vrt-light`, `vrt-phone` |
| DeleteAndUndo | Behaviour | none, behaviour only |
| SelectRange | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| DeleteAndUndo | Delete, then Ctrl Z | Row is back in the same place with focus |
| SelectRange | Space on row 2, Shift Space on row 5 | 4 rows ticked; status says "4 chosen" |
