---
kind: component
id: Switch
story: Inputs/Switch
---

# Switch

Turns one setting on or off at once.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| checked | boolean | required | - |
| label | string | required | The setting, not "on" |
| description | string | none | - |
| blockedReason | string | none | - |
| onChange | (on) => Promise | required | If it fails, switch goes back |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Work at once, with no Save button. | review |
| Must | Show a tick on the knob when on, so colour is not the only sign. | review |
| Must | Go back and show an error Toast if saving fails. | test |

## Not allowed

- Switch inside a form with a Save button (use Checkbox)

## Keys

| Key | What it does |
|---|---|
| Space, Enter | Turns it on or off |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Off, on, focus, blocked | `vrt-light`, `vrt-dark`, `vrt-rtl`, `vrt-contrast` |
| InARow | Label, text, switch | `vrt-light`, `vrt-compact` |
| Toggle | Behaviour | none, behaviour only |
| SaveFails | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Toggle | Click the label, press Space | role switch, aria-checked true, then false |
| SaveFails | onChange rejects | Switch is off again; an alert says why |
