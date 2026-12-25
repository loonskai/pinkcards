---
kind: component
id: Combobox
story: Inputs/Combobox
---

# Combobox

Pick one or several from a long list by typing. For 6 options or fewer use RadioGroup or Checkbox.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| options | { id, label, group? }[] | required | - |
| value | id or id[] | required | - |
| multiple | boolean | false | - |
| label | string | required | - |
| emptyText | (query) => string | required | Quote what was typed |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Match both the native name and the English name. | test |
| Must | Show how many match: "3 of 104". | test |
| Must | Keep focus in the field; the active row is aria-activedescendant. | test |
| Must | Put Select all and Clear outside the listbox, not inside it. | axe |
| Must not | Use flags for languages. | review |

## Not allowed

- multiple with fewer than 4 options (use Checkbox)
- group headings while a search is active

## Keys

| Key | What it does |
|---|---|
| Arrow down, Arrow up | Opens, then moves the active row |
| Enter | Picks the row; closes when picking one |
| Space | Picks the row when picking several |
| Escape | Closes and keeps the old choice |
| Home, End | First and last row |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Closed | Empty and chosen | `vrt-light`, `vrt-dark` |
| OpenSingle | Query "po", one active, one chosen | `vrt-light`, `vrt-dark`, `vrt-phone` |
| OpenMultiple | Groups, two chosen | `vrt-light`, `vrt-dark`, `vrt-compact` |
| NothingFound | Quoted text | `vrt-light` |
| PickWithKeyboard | Behaviour | none, behaviour only |
| PickSeveral | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| PickWithKeyboard | Type "pol", Arrow down, Enter | Value is pl; list closed; focus in the field |
| PickSeveral | Space on two rows, click Clear | onChange got two ids, then none; list stayed open |
