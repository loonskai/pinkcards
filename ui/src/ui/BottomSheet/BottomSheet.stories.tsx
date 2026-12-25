import { useState } from 'react';
import { expect, fireEvent, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { FilterChip } from '../FilterChip/FilterChip';
import { BottomSheet } from './BottomSheet';

const row = { display: 'flex', flexWrap: 'wrap' as const, gap: 12 };

const meta = preview.meta({
  title: 'Overlays/BottomSheet',
  component: BottomSheet,
  args: {
    open: true,
    title: 'Filter cards',
    children: null,
    action: { label: 'Show 58 cards', onClick: fn() },
    onReset: fn(),
    onClose: fn(),
  },
});

export const Filter = meta.story({
  tags: ['vrt-dark', 'vrt-phone', 'vrt-rtl'],
  render: (args) => (
    <BottomSheet {...args}>
      <div style={row}>
        <FilterChip label="French" on touch onChange={() => {}} />
        <FilterChip label="Due" count={26} touch onChange={() => {}} />
        <FilterChip label="Zotero" count={9} touch onChange={() => {}} />
      </div>
    </BottomSheet>
  ),
});

export const LiveCount = meta.story({
  render: () => {
    const [zotero, setZotero] = useState(false);
    const count = zotero ? 9 : 58;
    return (
      <BottomSheet
        open
        title="Filter cards"
        action={{ label: `Show ${count} cards`, onClick: fn() }}
        onReset={() => setZotero(false)}
        onClose={fn()}
      >
        <div style={row}>
          <FilterChip label="French" on touch onChange={() => {}} />
          <FilterChip label="Due" count={26} touch onChange={() => {}} />
          <FilterChip label="Zotero" count={9} on={zotero} touch onChange={setZotero} />
        </div>
      </BottomSheet>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole('button', { name: 'Show 58 cards' })).toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Zotero 9' }));
    await expect(canvas.getByRole('button', { name: 'Show 9 cards' })).toBeInTheDocument();
  },
});

export const TapOutside = meta.story({
  render: (args) => (
    <BottomSheet open title="Filter cards" onClose={args.onClose}>
      <p>Filters</p>
    </BottomSheet>
  ),
  play: async ({ canvas, args }) => {
    const dialog = canvas.getByRole('dialog');
    fireEvent.click(dialog);
    await expect(args.onClose).toHaveBeenCalledTimes(1);
  },
});
