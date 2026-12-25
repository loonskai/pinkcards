import { useState } from 'react';
import { expect } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { StatusPill, type StatusKind } from './StatusPill';

const row = { display: 'flex', alignItems: 'center', gap: 16, flexWrap: 'wrap' as const };
const col = { display: 'flex', flexDirection: 'column' as const, gap: 20 };

const meta = preview.meta({
  title: 'Feedback/StatusPill',
  component: StatusPill,
  args: { status: 'synced' },
});

export const All = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  render: () => (
    <div style={col}>
      <div style={row}>
        <StatusPill status="synced" />
        <StatusPill status="syncing" />
        <StatusPill status="lost" />
        <StatusPill status="look" />
        <StatusPill status="paused" />
        <StatusPill status="none" />
      </div>
      <div style={row}>
        <StatusPill status="synced" size="lg" />
        <StatusPill status="syncing" size="lg" detail="12 of 34" />
        <StatusPill status="lost" size="lg" />
      </div>
    </div>
  ),
});

export const Announces = meta.story({
  render: () => {
    const [status, setStatus] = useState<StatusKind>('syncing');
    return (
      <div style={row}>
        {status === 'syncing' ? (
          <StatusPill status="syncing" detail="12 of 34" subject="Zotero" />
        ) : (
          <StatusPill status={status} subject="Zotero" />
        )}
        <Button onClick={() => setStatus('synced')}>Finish sync</Button>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const region = canvas.getByRole('status');
    await expect(region).toHaveTextContent('');
    await userEvent.click(canvas.getByRole('button', { name: 'Finish sync' }));
    await expect(region).toHaveTextContent('Zotero synced');
  },
});
