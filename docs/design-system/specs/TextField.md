---
kind: component
id: TextField
story: Inputs/TextField
---

# TextField

One line or several lines of text, with its label, hint and error.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| label | string | required | Always visible above the field |
| value / onChange | string / fn | required | - |
| hint | string | none | Below the field |
| error | string | none | Above the field; says how to fix it |
| warning | string | none | Can be ignored |
| multiline | boolean | false | - |
| kind | text, email, secret | text | secret has Copy |
| readOnly | boolean | false | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Keep the label visible; placeholder is only an example. | axe |
| Must | Check when leaving the field, not while typing. Once wrong, re-check on every letter. | test |
| Must | Link error and hint with aria-describedby and set aria-invalid. | test |
| Must not | Clear what was typed when there is an error. | test |

## Not allowed

- error together with warning
- readOnly together with error
- secret together with multiline

## Keys

| Key | What it does |
|---|---|
| Tab | Enters and leaves the field |
| Enter | Sends the form (one line) or adds a line (several lines) |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Empty, filled, focus, error, warning, read only, secret | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| Multiline | Two lines, then ten with scroll | `vrt-light`, `vrt-compact` |
| ValidateOnBlur | Behaviour | none, behaviour only |
| CopySecret | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| ValidateOnBlur | Type "sam@example", press Tab, then add ".com" | No error while typing; error after Tab; error gone after the fix |
| CopySecret | Click Copy | Clipboard holds the key; button says "Copied" for 4 s |
