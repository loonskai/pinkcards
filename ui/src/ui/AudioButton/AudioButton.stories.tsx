import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { AudioButton } from './AudioButton';

const row = { display: 'flex', alignItems: 'center', gap: 20, flexWrap: 'wrap' as const };

const meta = preview.meta({
  title: 'Learning/AudioButton',
  component: AudioButton,
  args: { src: '/audio/sample.mp3', label: 'Play the sentence', onPlay: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-contrast'],
  render: (args) => (
    <div style={row}>
      <AudioButton src="/audio/a.mp3" label="Play the sentence" onPlay={args.onPlay} />
      <AudioButton src="/audio/a.mp3" label="Play the sentence" state="playing" onPlay={args.onPlay} />
      <AudioButton src="/audio/a.mp3" label="Play the sentence" state="loading" onPlay={args.onPlay} />
      <AudioButton label="Play the sentence" />
      <AudioButton src="/audio/a.mp3" label="Play the sentence" speed={1} onSpeedChange={fn()} onPlay={args.onPlay} />
    </div>
  ),
});

export const PlayAndStop = meta.story({
  play: async ({ canvas, userEvent, args }) => {
    const btn = canvas.getByRole('button', { name: 'Play the sentence' });
    await userEvent.click(btn);
    await expect(canvas.getByRole('button', { name: 'Stop' })).toBeInTheDocument();
    await expect(args.onPlay).toHaveBeenCalledTimes(1);
    await userEvent.click(canvas.getByRole('button', { name: 'Stop' }));
    await expect(canvas.getByRole('button', { name: 'Play the sentence' })).toBeInTheDocument();
  },
});

export const OnlyOne = meta.story({
  render: () => (
    <div style={row}>
      <AudioButton src="/audio/a.mp3" label="Play A" onPlay={fn()} />
      <AudioButton src="/audio/b.mp3" label="Play B" onPlay={fn()} />
    </div>
  ),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Play A' }));
    await expect(canvas.getByRole('button', { name: 'Stop' })).toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Play B' }));
    await expect(canvas.getByRole('button', { name: 'Play A' })).toBeInTheDocument();
    await expect(canvas.getByRole('button', { name: 'Stop' })).toBeInTheDocument();
  },
});
