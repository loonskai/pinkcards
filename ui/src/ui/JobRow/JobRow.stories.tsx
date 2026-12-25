import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { JobRow } from './JobRow';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 16, maxWidth: 600 };

const meta = preview.meta({
  title: 'Feedback/JobRow',
  component: JobRow,
  args: { kind: 'push', state: 'running', done: 12, total: 34 },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-compact', 'vrt-contrast'],
  render: () => (
    <div style={col}>
      <JobRow kind="sync" state="waiting" meta="Queued" />
      <JobRow kind="push" state="running" done={12} total={34} meta="about 20 seconds" onStop={fn()} />
      <JobRow kind="push" state="done" done={34} total={34} meta="Just now" action={{ label: 'Open deck', onClick: fn() }} />
      <JobRow
        kind="push"
        state="partly"
        done={31}
        total={34}
        failedIds={['c-1', 'c-2', 'c-3']}
        error="Anki closed while working"
        onRetry={fn()}
      />
      <JobRow kind="export" state="failed" error="Could not write file" onRetry={fn()} />
      <JobRow kind="push" state="stopped" done={12} total={34} meta="22 remaining" onRetry={fn()} />
    </div>
  ),
});

export const Stop = meta.story({
  render: () => {
    const [stopped, setStopped] = useState(false);
    const onStop = fn(() => setStopped(true));
    return (
      <div style={col}>
        {stopped ? (
          <JobRow kind="push" state="stopped" done={12} total={34} />
        ) : (
          <JobRow kind="push" state="running" done={12} total={34} onStop={onStop} />
        )}
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Stop' }));
    await expect(canvas.getByText('Stopped, 12 pushed')).toBeInTheDocument();
  },
});

export const RetryFailed = meta.story({
  args: { onRetry: fn() },
  render: (args) => {
    const [retrying, setRetrying] = useState(false);
    const failedIds = ['card-1', 'card-2', 'card-3'];
    return (
      <div style={col}>
        {retrying ? (
          <JobRow kind="push" state="running" done={0} total={3} />
        ) : (
          <JobRow
            kind="push"
            state="partly"
            done={31}
            total={34}
            failedIds={failedIds}
            error="Anki closed while working"
            onRetry={(ids) => {
              args.onRetry?.(ids);
              setRetrying(true);
            }}
          />
        )}
      </div>
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Try 3 again' }));
    await expect(args.onRetry).toHaveBeenCalledWith(['card-1', 'card-2', 'card-3']);
    await expect(canvas.getByText('Pushing to Anki')).toBeInTheDocument();
  },
});
