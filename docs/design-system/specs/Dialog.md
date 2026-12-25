---
kind: component
id: Dialog
story: Overlays/Dialog
---

# Dialog

Stops everything for one decision. Used only for things you cannot undo.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| title | string | required | A question that names the thing |
| children | ReactNode | required | - |
| confirmLabel | string | required | Same verb as the title |
| cancelLabel | string | "Cancel" | - |
| kind | normal, danger | normal | - |
| typeToConfirm | string | none | For many items or an account |
| onConfirm, onCancel | () => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Put first focus on the safe button, or on the field when typing is needed. | test |
| Must | Keep Tab inside and give focus back to the button that opened it. | test |
| Must | Ignore a second click for 300 ms on danger. | test |
| Must not | Open on top of another dialog. | lint |
| Should not | Be used where Undo in a Toast works. | review |

## Not allowed

- typeToConfirm with kind normal
- a close icon with kind danger (use the button)

## Keys

| Key | What it does |
|---|---|
| Escape | Same as Cancel; focus goes back to the opener |
| Tab, Shift Tab | Moves inside only |
| Enter | Presses the focused button, never Delete by default |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Danger | With typing | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl`, `vrt-contrast` |
| Normal | Two buttons | `vrt-light`, `vrt-dark` |
| FocusTrap | Behaviour | none, behaviour only |
| TypeToConfirm | Behaviour | none, behaviour only |
| EscapeCancels | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| FocusTrap | Open, Tab five times | Focus starts on "Keep them" and never leaves the dialog |
| TypeToConfirm | Type "delet", then "e" | Button blocked, then possible; onConfirm called once after a double click |
| EscapeCancels | Press Escape | onCancel called; opener has focus |
