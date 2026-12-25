import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Checkbox } from './Checkbox';

const row = { display: 'flex', alignItems: 'center', gap: 24, flexWrap: 'wrap' as const };
const cardGrid = { display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: 18, maxWidth: 540 };
const col = { display: 'flex', flexDirection: 'column' as const, gap: 4 };

const meta = preview.meta({
  title: 'Inputs/Checkbox',
  component: Checkbox,
  args: { checked: false, label: 'Send a weekly mail', onChange: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      focusVisible: '[data-state="focus"] input',
    },
  },
  render: (args) => (
    <div style={row}>
      <Checkbox checked={false} label="Send a weekly mail" onChange={args.onChange} />
      <Checkbox checked={true} label="Send a weekly mail" onChange={args.onChange} />
      <Checkbox checked="some" label="All decks" onChange={args.onChange} />
      <span data-state="focus">
        <Checkbox checked={true} label="French" onChange={args.onChange} />
      </span>
      <Checkbox checked={false} label="I agree" error="Required" onChange={args.onChange} />
    </div>
  ),
});

export const Cards = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone'],
  render: (args) => (
    <div style={cardGrid}>
      <Checkbox
        look="card"
        checked={true}
        label="Sentences"
        description="A new one each time"
        onChange={args.onChange}
      />
      <Checkbox
        look="card"
        checked={false}
        label="Audio"
        description="Hear the word"
        onChange={args.onChange}
      />
    </div>
  ),
});

export const ClickTheLabel = meta.story({
  render: (args) => {
    const [checked, setChecked] = useState(false);
    return (
      <Checkbox
        checked={checked}
        label="Send a weekly mail"
        onChange={(next) => {
          setChecked(next);
          args.onChange(next);
        }}
      />
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    const labelText = canvas.getByText('Send a weekly mail');
    const labelEl = labelText.closest('label')!;
    await expect(labelEl.getBoundingClientRect().height).toBeGreaterThanOrEqual(44);
    await userEvent.click(labelText);
    await expect(args.onChange).toHaveBeenLastCalledWith(true);
    const input = canvas.getByRole('checkbox', { name: 'Send a weekly mail' });
    input.focus();
    await userEvent.keyboard(' ');
    await expect(args.onChange).toHaveBeenLastCalledWith(false);
  },
});

export const Parent = meta.story({
  render: () => {
    const [items, setItems] = useState([false, false, false]);
    const allOn = items.every(Boolean);
    const someOn = items.some(Boolean) && !allOn;
    const parentState = allOn ? true : someOn ? 'some' : false;
    const names = ['French', 'Polish', 'English'];
    return (
      <div style={col}>
        <Checkbox
          checked={parentState}
          label="All decks"
          onChange={(next) => setItems([next, next, next])}
        />
        {names.map((name, idx) => (
          <Checkbox
            key={name}
            checked={items[idx]}
            label={name}
            onChange={(next) => setItems((prev) => prev.map((v, i) => (i === idx ? next : v)))}
          />
        ))}
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const parent = canvas.getByRole('checkbox', { name: 'All decks' });
    await userEvent.click(canvas.getByRole('checkbox', { name: 'French' }));
    await expect(parent).toHaveAttribute('aria-checked', 'mixed');
    await userEvent.click(parent);
    await expect(canvas.getByRole('checkbox', { name: 'French' })).toBeChecked();
    await expect(canvas.getByRole('checkbox', { name: 'Polish' })).toBeChecked();
    await expect(canvas.getByRole('checkbox', { name: 'English' })).toBeChecked();
  },
});
