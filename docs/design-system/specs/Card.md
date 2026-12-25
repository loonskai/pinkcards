---
kind: component
id: Card
story: Data/Card
---

# Card

The base surface. Every page is made of these.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| glow | boolean | false | - |
| padding | none, md | md | none for lists to the edge |
| as | section, article, div | section | - |
| title | string | none | Names the section |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Contain surfaces, never another Card. | lint |
| Must | Have one glow at most on a page. None in high contrast. | review |

## Not allowed

- glow in high contrast
- glow with padding none

## Keys

| Key | What it does |
|---|---|
| none | Not reachable by itself |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | Plain, glow | `vrt-light`, `vrt-dark`, `vrt-compact`, `vrt-contrast` |
