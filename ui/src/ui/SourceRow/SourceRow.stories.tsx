import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { SourceRow } from './SourceRow';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 16, maxWidth: 600 };

const meta = preview.meta({
  title: 'Data/SourceRow',
  component: SourceRow,
  args: {
    source: { name: 'Zotero', logo: 'Z', words: 218, lastSync: '5 minutes ago' },
    status: 'synced',
    onAction: fn(async () => {}),
  },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
  render: (args) => (
    <div style={col}>
      <SourceRow
        source={{ name: 'Zotero', logo: 'Z', words: 218, lastSync: '5 minutes ago' }}
        status="synced"
        onAction={args.onAction}
      />
      <SourceRow
        source={{ name: 'Google Sheets', logo: 'G', detail: 'Reading French sheet' }}
        status="syncing"
        progress={{ done: 12, total: 34 }}
        onAction={args.onAction}
      />
      <SourceRow
        source={{ name: 'Readwise', logo: 'R', detail: 'Key no longer works' }}
        status="lost"
        onAction={args.onAction}
      />
      <SourceRow
        source={{ name: 'AnkiConnect', logo: 'A', detail: 'Deck "Polish" missing' }}
        status="look"
        onAction={args.onAction}
      />
      <SourceRow
        source={{ name: 'Kindle', logo: 'K', detail: 'Paused by you' }}
        status="paused"
        onAction={args.onAction}
      />
      <SourceRow
        source={{ name: 'Your own API', logo: '+', detail: 'Send words from anything' }}
        status="none"
        onAction={args.onAction}
      />
    </div>
  ),
});

export const SyncFails = meta.story({
  render: () => (
    <div style={col}>
      <SourceRow
        source={{ name: 'Zotero', logo: 'Z', words: 218, lastSync: '5 minutes ago' }}
        status="synced"
        onAction={() =>
          new Promise((_, reject) => {
            setTimeout(() => reject(new Error('Zotero unreachable')), 60);
          })
        }
      />
    </div>
  ),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Sync' }));
    await expect(canvas.getByRole('button', { name: 'Syncing' })).toBeInTheDocument();
    await waitFor(() => {
      expect(canvas.getByRole('button', { name: 'Fix' })).toBeInTheDocument();
    });
    await expect(canvas.getByText('Connection lost')).toBeInTheDocument();
  },
});
