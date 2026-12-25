---
kind: component
id: Button
story: Actions/Button
---

# Button

Starts something. One main button per screen, everything else quieter.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| variant | primary, secondary, ghost, danger, danger-quiet | secondary | - |
| size | sm, md, lg | md | lg on phone |
| icon | IconName | none | Before the text |
| busy | { done, total } or true | none | Shows progress inside the button |
| done | string | none | Text shown for a moment, then back |
| doneFor | number of ms | 4000 | How long done is shown |
| blockedReason | string | none | Makes the button aria-disabled and explains why |
| onClick | (event) => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Have at most one primary button in a view. | review |
| Must | Say what happens: "Delete 4 cards", not "OK". | review |
| Must | Use blockedReason instead of the disabled attribute, so the button stays in the tab order. | test |
| Should | Go back to the normal text 4 seconds after done. | test |

## Not allowed

- busy together with done
- blockedReason together with busy
- size sm with variant primary
- danger next to primary in one row

## Keys

| Key | What it does |
|---|---|
| Enter, Space | Runs onClick |
| Tab | Reaches the button, also when blocked |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Variants | All kinds, all states in one grid | `vrt-light`, `vrt-dark`, `vrt-contrast` |
| Sizes | sm, md, lg | `vrt-light`, `vrt-compact` |
| Busy | 12 of 34 | `vrt-light`, `vrt-dark` |
| LongText | German and Arabic text, one line | `vrt-light`, `vrt-rtl` |
| Click | Behaviour | none, behaviour only |
| Blocked | Behaviour | none, behaviour only |
| DoneThenBack | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Click | Click, then press Enter and Space | onClick called 3 times |
| Blocked | Click and press Enter | onClick not called; the reason is the accessible description; button has focus |
| DoneThenBack | Set done with doneFor 100, wait | The normal text is back; width did not jump |
