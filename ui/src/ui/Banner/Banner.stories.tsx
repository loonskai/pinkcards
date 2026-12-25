import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { Banner } from './Banner';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 16, maxWidth: 600 };

const meta = preview.meta({
  title: 'Feedback/Banner',
  component: Banner,
  args: { kind: 'info', children: 'You are offline. Answers are saved here and sent later.' },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-contrast'],
  render: () => (
    <div style={col}>
      <Banner kind="error" action={{ label: 'Connect again', onClick: fn() }}>
        <strong>Zotero is not connected.</strong> No new words since Tuesday.
      </Banner>
      <Banner kind="info">
        You are offline. Answers are saved here and sent later.
      </Banner>
      <Banner
        kind="neutral"
        action={{ label: 'See Plus', onClick: fn() }}
        onHide={fn()}
      >
        12 of 100 free cards left this month.
      </Banner>
    </div>
  ),
});

export const GoesAway = meta.story({
  render: () => {
    const [connected, setConnected] = useState(false);
    return (
      <div style={col}>
        {!connected && (
          <Banner kind="error" action={{ label: 'Connect again', onClick: () => setConnected(true) }}>
            <strong>Zotero is not connected.</strong> No new words since Tuesday.
          </Banner>
        )}
        <Button onClick={() => setConnected(true)}>Reconnect</Button>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole('alert')).toBeInTheDocument();
    const reconnect = canvas.getByRole('button', { name: 'Reconnect' });
    await userEvent.click(reconnect);
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
    await expect(reconnect).toHaveFocus();
  },
});
