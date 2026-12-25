import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { RatingBar, type Rating } from './RatingBar';

const INTERVALS = {
  again: '10 min',
  hard: '2 days',
  good: '5 days',
  easy: '12 days',
};

const box = { maxWidth: 560 };

const meta = preview.meta({
  title: 'Learning/RatingBar',
  component: RatingBar,
  args: { intervals: INTERVALS, onRate: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      hover: '[role="group"] button:nth-child(2)',
      active: '[role="group"] button:nth-child(3)',
      focusVisible: '[role="group"] button:nth-child(4)',
    },
  },
  render: (args) => (
    <div style={box}>
      <RatingBar
        intervals={INTERVALS}
        lastRated="good"
        onRate={args.onRate}
        onUndo={fn()}
      />
    </div>
  ),
});

export const Phone = meta.story({
  tags: ['vrt-dark', 'vrt-phone'],
  render: (args) => (
    <div style={{ maxWidth: 360 }}>
      <RatingBar intervals={INTERVALS} phone onRate={args.onRate} />
    </div>
  ),
});

export const KeysOneToFour = meta.story({
  play: async ({ userEvent, args }) => {
    await userEvent.keyboard('3');
    await expect(args.onRate).toHaveBeenCalledTimes(1);
    await expect(args.onRate).toHaveBeenCalledWith('good');
  },
});

export const DoublePress = meta.story({
  play: async ({ userEvent, args }) => {
    await userEvent.keyboard('3');
    await userEvent.keyboard('3');
    await expect(args.onRate).toHaveBeenCalledTimes(1);
  },
});

export const Undo = meta.story({
  render: () => {
    const [card, setCard] = useState(1);
    const [last, setLast] = useState<Rating | undefined>(undefined);
    const onUndo = fn(() => {
      setCard(1);
      setLast(undefined);
    });
    return (
      <div style={box}>
        <p>Card {card}: bouleversé</p>
        <RatingBar
          cardKey={card}
          intervals={INTERVALS}
          lastRated={last}
          onRate={(r) => {
            setLast(r);
            setCard(2);
          }}
          onUndo={last ? onUndo : undefined}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.keyboard('3');
    await expect(canvas.getByText('Card 2: bouleversé')).toBeInTheDocument();
    await expect(canvas.getByText('Rated Good.')).toBeInTheDocument();
    await userEvent.keyboard('{Control>}z{/Control}');
    await expect(canvas.getByText('Card 1: bouleversé')).toBeInTheDocument();
  },
});
