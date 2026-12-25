import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { IconButton } from './IconButton';

const row = { display: 'flex', alignItems: 'center', gap: 20, flexWrap: 'wrap' as const };
const col = { display: 'flex', flexDirection: 'column' as const, gap: 24 };

const meta = preview.meta({
  title: 'Actions/IconButton',
  component: IconButton,
  args: { icon: 'bell', label: 'Notifications', onClick: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-contrast'],
  parameters: {
    pseudo: {
      hover: '[data-state="hover"] button',
      focusVisible: '[data-state="focus"] button',
    },
  },
  render: (args) => (
    <div style={col}>
      <div style={row}>
        <IconButton icon="bell" label="Notifications" onClick={args.onClick} />
        <span data-state="hover">
          <IconButton icon="bell" label="Notifications" onClick={args.onClick} />
        </span>
        <span data-state="focus">
          <IconButton icon="bell" label="Notifications" onClick={args.onClick} />
        </span>
        <IconButton icon="mic" label="Speak the answer" pressed onClick={args.onClick} />
        <IconButton icon="mic" label="Speak the answer" blockedReason="Microphone unavailable" onClick={args.onClick} />
      </div>
      <div style={row}>
        <IconButton icon="speaker" label="Play the sentence" filled onClick={args.onClick} />
        <IconButton icon="bell" label="Notifications" count={3} onClick={args.onClick} />
        <IconButton icon="speaker" label="Play the sentence" filled size="lg" onClick={args.onClick} />
      </div>
    </div>
  ),
});

export const Badge = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: (args) => (
    <div style={row}>
      <IconButton icon="bell" label="Notifications" count={1} onClick={args.onClick} />
      <IconButton icon="bell" label="Notifications" count={9} onClick={args.onClick} />
      <IconButton icon="bell" label="Notifications" count={14} onClick={args.onClick} />
    </div>
  ),
});

export const Tooltip = meta.story({
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole('button', { name: 'Notifications' });
    await userEvent.tab();
    await expect(button).toHaveFocus();
    await expect(canvas.getByRole('tooltip')).toHaveTextContent('Notifications');
    await userEvent.keyboard('{Escape}');
    await expect(canvas.queryByRole('tooltip')).not.toBeInTheDocument();
    await expect(button).toHaveFocus();
  },
});

export const Toggle = meta.story({
  render: (args) => {
    const [pressed, setPressed] = useState(false);
    return (
      <IconButton
        icon="mic"
        label="Speak the answer"
        pressed={pressed}
        onClick={(e) => {
          setPressed((p) => !p);
          args.onClick(e);
        }}
      />
    );
  },
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole('button', { name: 'Speak the answer' });
    await expect(button).toHaveAttribute('aria-pressed', 'false');
    await userEvent.click(button);
    await expect(button).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(button);
    await expect(button).toHaveAttribute('aria-pressed', 'false');
  },
});

export const CountInLabel = meta.story({
  render: (args) => (
    <IconButton icon="bell" label="Notifications" count={3} onClick={args.onClick} />
  ),
  play: async ({ canvas }) => {
    const button = canvas.getByRole('button', { name: 'Notifications, 3 new' });
    await expect(button).toBeInTheDocument();
  },
});
