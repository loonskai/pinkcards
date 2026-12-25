import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { PlayButton } from './PlayButton';

const row = { display: 'flex', alignItems: 'center', gap: 24, flexWrap: 'wrap' as const };

const meta = preview.meta({
  title: 'Actions/PlayButton',
  component: PlayButton,
  args: {
    label: 'Start review, 24 cards, about 6 minutes',
    onClick: fn(),
  },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  parameters: {
    pseudo: {
      hover: '[data-state="hover"] button',
      focusVisible: '[data-state="focus"] button',
    },
  },
  render: (args) => (
    <div style={row}>
      <PlayButton {...args} />
      <span data-state="hover">
        <PlayButton {...args} />
      </span>
      <span data-state="focus">
        <PlayButton {...args} />
      </span>
    </div>
  ),
});

export const Start = meta.story({
  play: async ({ canvas, userEvent, args }) => {
    const btn = canvas.getByRole('button', { name: /24 cards/ });
    btn.focus();
    await userEvent.keyboard('{Enter}');
    await expect(args.onClick).toHaveBeenCalledTimes(1);
  },
});
