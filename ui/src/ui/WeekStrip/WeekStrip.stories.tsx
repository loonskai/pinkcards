import { useState } from 'react';
import { expect } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { WeekStrip, type WeekDay } from './WeekStrip';

// Fixed week: Mon 2026-05-04 .. Sun 2026-05-10
const DAYS: WeekDay[] = [
  { date: '2026-05-04', state: 'reviewed' },
  { date: '2026-05-05', state: 'reviewed' },
  { date: '2026-05-06', state: 'word' },
  { date: '2026-05-07', state: 'off' },
  { date: '2026-05-08', state: 'reviewed' },
  { date: '2026-05-09', state: 'none' },
  { date: '2026-05-10', state: 'none' },
];

const meta = preview.meta({
  title: 'Learning/WeekStrip',
  component: WeekStrip,
  args: { days: DAYS, today: '2026-05-08', locale: 'en-GB' },
});

export const Week = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
});

export const WeekStart = meta.story({
  render: () => {
    const [locale, setLocale] = useState<'en-US' | 'pl-PL'>('en-US');
    return (
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <WeekStrip days={DAYS} today="2026-05-08" locale={locale} />
        <div>
          <Button onClick={() => setLocale('pl-PL')}>Switch to Polish</Button>
        </div>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const firstUs = canvas.getAllByRole('listitem')[0];
    await expect(firstUs).toHaveAttribute('aria-label', expect.stringMatching(/^Sunday/));
    await userEvent.click(canvas.getByRole('button', { name: 'Switch to Polish' }));
    const firstPl = canvas.getAllByRole('listitem')[0];
    await expect(firstPl).toHaveAttribute('aria-label', expect.stringMatching(/^poniedziałek/i));
  },
});
