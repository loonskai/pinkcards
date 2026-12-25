---
kind: component
id: PlanCard
story: Data/PlanCard
---

# PlanCard

Free or Plus, with what you get and the price.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| plan | free, plus | required | Two plans only |
| price | { amount, currency, period } | required | Real prices still to be decided |
| features | string[] | required | Up to 5 |
| current | boolean | false | - |
| onChoose | () => void | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Show the full price with period and tax before paying. | review |
| Must | Make staying as easy to see as buying. | review |

## Not allowed

- current with a primary button

## Keys

| Key | What it does |
|---|---|
| Tab | The button in each card |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Both | Free is current | `vrt-light`, `vrt-dark`, `vrt-phone`, `vrt-rtl` |
| Choose | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| Choose | Click "Get Plus" | onChoose called with plus |
