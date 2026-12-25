---
kind: component
id: AudioButton
story: Learning/AudioButton
---

# AudioButton

Plays a word or a sentence.

## Props

| Prop | Type or values | Default | Note |
|---|---|---|---|
| src | url | required | - |
| label | string | required | What will be played |
| autoplay | boolean | from settings | - |
| speed | 0.75, 1 | 1 | - |

## Rules

| Level | Statement | Checked by |
|---|---|---|
| Must | Stop any other sound first. | test |
| Must | Stay quiet by itself unless the person turned autoplay on. | test |
| Must | Change the name to Stop while playing. | test |

## Not allowed

- autoplay on the question side when the sound gives away the word

## Keys

| Key | What it does |
|---|---|
| Enter, Space | Plays or stops |
| P | Plays, when not typing |

## Stories

| Story | Shows | Tags for pictures |
|---|---|---|
| States | Ready, playing, loading, none | `vrt-light`, `vrt-dark`, `vrt-contrast` |
| PlayAndStop | Behaviour | none, behaviour only |
| OnlyOne | Behaviour | none, behaviour only |

## Behaviour tests

| Story | Do | Expect |
|---|---|---|
| PlayAndStop | Click, click | Name is "Stop", then "Play the sentence"; play called once |
| OnlyOne | Play A, play B | A is stopped |
