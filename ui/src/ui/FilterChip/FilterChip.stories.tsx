import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { FilterChip } from './FilterChip';

const row = { display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' as const };
const col = { display: 'flex', flexDirection: 'column' as const, gap: 16 };

const meta = preview.meta({
  title: 'Inputs/FilterChip',
  component: FilterChip,
  args: { label: 'Due', count: 26, onChange: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      hover: '[data-state="hover"] button',
      focusVisible: '[data-state="focus"] button',
    },
  },
  render: (args) => (
    <div style={col}>
      <div style={row}>
        <FilterChip label="Due" count={26} on={false} onChange={args.onChange} />
        <FilterChip label="French" count={412} on={true} onChange={args.onChange} />
        <span data-state="hover">
          <FilterChip label="Due" count={26} on={false} onChange={args.onChange} />
        </span>
        <span data-state="focus">
          <FilterChip label="French" count={412} on={true} onChange={args.onChange} />
        </span>
        <FilterChip label="Failed" count={0} on={false} onChange={args.onChange} />
      </div>
      <div style={row}>
        <FilterChip kind="remove" label="Zotero" onChange={args.onChange} />
        <FilterChip label="Due" count={26} on={false} touch onChange={args.onChange} />
        <FilterChip label="French" on={true} touch onChange={args.onChange} />
      </div>
    </div>
  ),
});

export const Row = meta.story({
  tags: ['vrt-light', 'vrt-phone', 'vrt-compact'],
  render: (args) => (
    <div style={row}>
      <FilterChip label="All" count={480} on={true} onChange={args.onChange} />
      <FilterChip label="Due" count={26} onChange={args.onChange} />
      <FilterChip label="French" count={412} on={true} onChange={args.onChange} />
      <FilterChip label="Polish" count={52} onChange={args.onChange} />
      <FilterChip label="English" count={16} onChange={args.onChange} />
      <FilterChip label="Approved" count={18} onChange={args.onChange} />
      <FilterChip label="Sent" count={390} onChange={args.onChange} />
      <FilterChip label="Failed" count={0} onChange={args.onChange} />
    </div>
  ),
});

export const Toggle = meta.story({
  render: (args) => {
    const [french, setFrench] = useState(false);
    const [due, setDue] = useState(false);
    return (
      <div style={row}>
        <FilterChip
          label="French"
          count={412}
          on={french}
          onChange={(next) => {
            setFrench(next);
            args.onChange(next);
          }}
        />
        <FilterChip
          label="Due"
          count={26}
          on={due}
          onChange={(next) => {
            setDue(next);
            args.onChange(next);
          }}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    const french = canvas.getByRole('button', { name: 'French 412' });
    const due = canvas.getByRole('button', { name: 'Due 26' });
    await userEvent.click(french);
    await userEvent.click(due);
    await expect(french).toHaveAttribute('aria-pressed', 'true');
    await expect(due).toHaveAttribute('aria-pressed', 'true');
    await expect(args.onChange).toHaveBeenCalledTimes(2);
  },
});

export const ZeroIsBlocked = meta.story({
  render: (args) => <FilterChip label="Failed" count={0} onChange={args.onChange} />,
  play: async ({ canvas, userEvent, args }) => {
    const failed = canvas.getByRole('button', { name: 'Failed 0' });
    await userEvent.click(failed);
    await expect(args.onChange).not.toHaveBeenCalled();
    await expect(failed).toHaveAttribute('aria-disabled', 'true');
    await expect(failed).toHaveAccessibleDescription('No failed cards');
  },
});
