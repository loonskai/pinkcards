import { useState } from 'react';
import { expect } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { StatTile } from './StatTile';

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))',
  gap: 18,
  maxWidth: 720,
};

const meta = preview.meta({
  title: 'Data/StatTile',
  component: StatTile,
  args: { label: 'Words you know', value: 1284, note: '32 more than last month' },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-compact'],
  render: () => (
    <div style={grid}>
      <StatTile label="Words you know" value={1284} note="32 more than last month" />
      <StatTile label="Right first time" value={86} unit="percent" note="Last 30 days" />
      <StatTile label="Right first time" value={null} unit="percent" notEnough note="Review 10 cards to see" />
    </div>
  ),
});

export const Formats = meta.story({
  render: () => {
    const [locale, setLocale] = useState<'en-GB' | 'pl-PL'>('en-GB');
    return (
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16, maxWidth: 260 }}>
        <StatTile label="Words you know" value={1284} locale={locale} />
        <Button onClick={() => setLocale('pl-PL')}>Switch to Polish</Button>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByText('1,284')).toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Switch to Polish' }));
    const expectedPl = new Intl.NumberFormat('pl-PL').format(1284);
    await expect(canvas.getByText(expectedPl)).toBeInTheDocument();
  },
});
