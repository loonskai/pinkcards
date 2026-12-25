import { useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Switch } from './Switch';

const row = { display: 'flex', alignItems: 'center', gap: 20, flexWrap: 'wrap' as const };
const box = { maxWidth: 520 };

const meta = preview.meta({
  title: 'Inputs/Switch',
  component: Switch,
  args: { checked: false, label: 'Daily reminder', onChange: fn(async () => {}) },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      focusVisible: '[data-state="focus"] button',
    },
  },
  render: (args) => (
    <div style={row}>
      <Switch checked={false} label="Off" hideLabel onChange={args.onChange} />
      <Switch checked={true} label="On" hideLabel onChange={args.onChange} />
      <span data-state="focus">
        <Switch checked={true} label="Focus" hideLabel onChange={args.onChange} />
      </span>
      <Switch checked={false} label="Blocked" hideLabel blockedReason="Needs AnkiConnect" onChange={args.onChange} />
    </div>
  ),
});

export const InARow = meta.story({
  tags: ['vrt-light', 'vrt-compact'],
  render: (args) => (
    <div style={box}>
      <Switch
        checked={true}
        label="Daily reminder"
        description="At 08:30, only if cards are due"
        onChange={args.onChange}
      />
    </div>
  ),
});

export const Toggle = meta.story({
  render: () => {
    const [on, setOn] = useState(false);
    return <Switch checked={on} label="Daily reminder" onChange={(next) => { setOn(next); }} />;
  },
  play: async ({ canvas, userEvent }) => {
    const sw = canvas.getByRole('switch', { name: 'Daily reminder' });
    await expect(sw).toHaveAttribute('aria-checked', 'false');
    await userEvent.click(canvas.getByText('Daily reminder'));
    await expect(sw).toHaveAttribute('aria-checked', 'true');
    sw.focus();
    await userEvent.keyboard(' ');
    await expect(sw).toHaveAttribute('aria-checked', 'false');
  },
});

export const SaveFails = meta.story({
  render: () => {
    const [on, setOn] = useState(false);
    return (
      <Switch
        checked={on}
        label="Daily reminder"
        onChange={async () => {
          setOn(false);
          throw new Error('Could not reach server');
        }}
      />
    );
  },
  play: async ({ canvas, userEvent }) => {
    const sw = canvas.getByRole('switch', { name: 'Daily reminder' });
    await userEvent.click(sw);
    await waitFor(() => {
      expect(sw).toHaveAttribute('aria-checked', 'false');
    });
    await expect(canvas.getByRole('alert')).toHaveTextContent('Could not reach server');
  },
});
