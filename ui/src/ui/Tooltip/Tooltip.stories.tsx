import { useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { Tooltip } from './Tooltip';

const meta = preview.meta({
  title: 'Overlays/Tooltip',
  component: Tooltip,
  args: {
    content: 'Play the sentence',
    shortcut: 'P',
    children: <Button onClick={fn()}>Play</Button>,
  },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  render: () => (
    <div style={{ display: 'flex', gap: 180, paddingTop: 120, paddingBottom: 40, flexWrap: 'wrap' }}>
      <Tooltip open content="Play the sentence" shortcut="P" side="top">
        <Button onClick={fn()}>Play</Button>
      </Tooltip>
      <Tooltip
        open
        kind="coach"
        title="Not sure?"
        content="Press the first letter and we give you a hint."
        side="top"
        onDismiss={fn()}
      >
        <Button onClick={fn()}>Hint</Button>
      </Tooltip>
    </div>
  ),
});

export const Sides = meta.story({
  tags: ['vrt-light'],
  render: () => (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 260px)', gap: 100, padding: 80 }}>
      <Tooltip open content="Top tip" side="top">
        <Button onClick={fn()}>Top</Button>
      </Tooltip>
      <Tooltip open content="Bottom tip" side="bottom">
        <Button onClick={fn()}>Bottom</Button>
      </Tooltip>
      <Tooltip open content="Start tip" side="start">
        <Button onClick={fn()}>Start</Button>
      </Tooltip>
      <Tooltip open content="End tip" side="end">
        <Button onClick={fn()}>End</Button>
      </Tooltip>
    </div>
  ),
});

export const HoverAndFocus = meta.story({
  render: () => (
    <div style={{ paddingTop: 64 }}>
      <Tooltip content="Play the sentence" shortcut="P" delay={50}>
        <Button onClick={fn()}>Play</Button>
      </Tooltip>
    </div>
  ),
  play: async ({ canvas, userEvent }) => {
    const btn = canvas.getByRole('button', { name: 'Play' });
    await userEvent.tab();
    await expect(btn).toHaveFocus();
    await waitFor(() => {
      const id = btn.getAttribute('aria-describedby');
      expect(id).toBeTruthy();
      expect(document.getElementById(id!)).toHaveTextContent('Play the sentence');
    });
    await userEvent.keyboard('{Escape}');
    await waitFor(() => {
      expect(btn.getAttribute('aria-describedby')).toBeFalsy();
    });
    await expect(btn).toHaveFocus();
  },
});

export const CoachOnce = meta.story({
  render: () => {
    const [seen, setSeen] = useState(false);
    return (
      <div style={{ paddingTop: 120 }}>
        <Tooltip
          kind="coach"
          open={!seen}
          title="Not sure?"
          content="Press the first letter and we give you a hint."
          onDismiss={() => setSeen(true)}
        >
          <Button onClick={fn()}>Hint</Button>
        </Tooltip>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole('status')).toHaveTextContent('Not sure?');
    await userEvent.click(canvas.getByRole('button', { name: 'Got it' }));
    await expect(canvas.queryByRole('status')).not.toBeInTheDocument();
  },
});
