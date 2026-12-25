import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { RadioGroup } from './RadioGroup';

const box = { maxWidth: 560 };

const meta = preview.meta({
  title: 'Inputs/RadioGroup',
  component: RadioGroup,
  args: {
    label: 'Review schedule',
    value: 'daily',
    options: [
      { id: 'daily', label: 'Every day' },
      { id: 'weekdays', label: 'Weekdays' },
      { id: 'manual', label: 'I decide' },
    ],
    onChange: fn(),
  },
});

export const Plain = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      focusVisible: '[role="radiogroup"] > div:nth-child(3) button',
    },
  },
});

export const Cards = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone'],
  parameters: {
    pseudo: {
      hover: '[role="radiogroup"] > div:nth-child(2) button',
    },
  },
  render: (args) => (
    <div style={box}>
      <RadioGroup
        label="Practice mode"
        look="card"
        value="type"
        options={[
          { id: 'type', label: 'Type the word', description: 'Best for spelling' },
          { id: 'say', label: 'Say the word', description: 'Hover' },
          { id: 'show', label: 'Just show it', description: 'Fastest' },
          { id: 'chat', label: 'Conversation', description: 'Needs Plus', blockedReason: 'Needs Plus' },
        ]}
        onChange={args.onChange}
      />
    </div>
  ),
});

export const ArrowKeys = meta.story({
  render: (args) => {
    const [value, setValue] = useState('type');
    return (
      <div style={box}>
        <RadioGroup
          label="Practice mode"
          look="card"
          value={value}
          options={[
            { id: 'type', label: 'Type the word', description: 'Best for spelling' },
            { id: 'say', label: 'Say the word', description: 'Hands-free' },
            { id: 'show', label: 'Just show it', description: 'Fastest' },
            { id: 'chat', label: 'Conversation', description: 'Needs Plus', blockedReason: 'Needs Plus' },
          ]}
          onChange={(next) => {
            setValue(next);
            args.onChange(next);
          }}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.tab();
    await expect(canvas.getByRole('radio', { name: /Type the word/ })).toHaveFocus();
    await userEvent.keyboard('{ArrowDown}');
    await expect(canvas.getByRole('radio', { name: /Say the word/ })).toHaveAttribute('aria-checked', 'true');
    await userEvent.keyboard('{ArrowDown}');
    await expect(canvas.getByRole('radio', { name: /Just show it/ })).toHaveAttribute('aria-checked', 'true');
    await userEvent.keyboard('{ArrowDown}');
    await expect(canvas.getByRole('radio', { name: /Type the word/ })).toHaveAttribute('aria-checked', 'true');
  },
});
