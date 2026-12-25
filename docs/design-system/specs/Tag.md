---
kind: component
id: Tag
story: Data/Tag
---

# Tag

Small facts: tag, level, language and keyboard key. Never clickable.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| kind | tag, level, language, key | tag | - |
| children | string | required | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Look flat with square corners. Round and outlined means clickable. | review |
| Must not | Have onClick. Use FilterChip. | lint |

## Not allowed

- onClick on any kind

## Keys

| Key | What it does |
|---|---|
| none | It is text |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| Kinds | All four | `vrt-light`, `vrt-dark`, `vrt-contrast` |
