import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { SegmentedControl } from './SegmentedControl';

const col = { display: 'flex', flexDirection: 'column' as const, alignItems: 'flex-start', gap: 20 };

const meta = preview.meta({
  title: 'Inputs/SegmentedControl',
  component: SegmentedControl,
  args: {
    label: 'Period',
    value: 'week',
    options: [
      { id: 'day', label: 'Day' },
      { id: 'week', label: 'Week' },
      { id: 'month', label: 'Month' },
    ],
    onChange: fn(),
  },
});

export const Sizes = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl'],
  parameters: {
    pseudo: {
      focusVisible: '[data-state="focus"] button[aria-checked="true"]',
      hover: '[data-state="focus"] button:nth-child(2)',
    },
  },
  render: (args) => (
    <div style={col}>
      <SegmentedControl
        label="View"
        value="list"
        options={[
          { id: 'list', label: 'List' },
          { id: 'table', label: 'Table' },
        ]}
        onChange={args.onChange}
      />
      <SegmentedControl
        label="Period"
        value="week"
        options={[
          { id: 'day', label: 'Day' },
          { id: 'week', label: 'Week' },
          { id: 'month', label: 'Month' },
        ]}
        onChange={args.onChange}
      />
      <span data-state="focus">
        <SegmentedControl
          label="Language"
          value="all"
          options={[
            { id: 'all', label: 'All' },
            { id: 'fr', label: 'FR' },
            { id: 'pl', label: 'PL' },
            { id: 'en', label: 'EN' },
          ]}
          onChange={args.onChange}
        />
      </span>
    </div>
  ),
});

export const LongText = meta.story({
  tags: ['vrt-phone'],
  render: (args) => (
    <SegmentedControl
      label="Zeitraum"
      value="woche"
      options={[
        { id: 'tag', label: 'Heute' },
        { id: 'woche', label: 'Woche' },
        { id: 'monat', label: 'Monat' },
      ]}
      onChange={args.onChange}
    />
  ),
});

export const ArrowKeys = meta.story({
  render: (args) => {
    const [value, setValue] = useState('day');
    return (
      <SegmentedControl
        label="Period"
        value={value}
        options={[
          { id: 'day', label: 'Day' },
          { id: 'week', label: 'Week' },
          { id: 'month', label: 'Month' },
        ]}
        onChange={(next) => {
          setValue(next);
          args.onChange(next);
        }}
      />
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    await userEvent.tab();
    await expect(canvas.getByRole('radio', { name: 'Day' })).toHaveFocus();
    await userEvent.keyboard('{ArrowRight}');
    await expect(canvas.getByRole('radio', { name: 'Week' })).toHaveAttribute('aria-checked', 'true');
    await userEvent.keyboard('{ArrowRight}');
    await expect(canvas.getByRole('radio', { name: 'Month' })).toHaveAttribute('aria-checked', 'true');
    await expect(args.onChange).toHaveBeenCalledTimes(2);
  },
});
