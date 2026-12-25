import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { PlanCard } from './PlanCard';

const meta = preview.meta({
  title: 'Data/PlanCard',
  component: PlanCard,
  args: {
    plan: 'free',
    price: { amount: '0', currency: '€' },
    features: ['100 cards a month', '2 sources'],
    current: true,
    onChoose: fn(),
  },
});

export const Both = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
  render: (args) => (
    <div
      style={{
        display: 'grid',
        gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))',
        gap: 18,
        maxWidth: 560,
      }}
    >
      <PlanCard
        plan="free"
        price={{ amount: '0', currency: '€' }}
        features={['100 cards a month', '2 sources']}
        current
        onChoose={args.onChoose}
      />
      <PlanCard
        plan="plus"
        price={{ amount: 'X', currency: '€', period: 'a month', taxNote: 'Includes VAT' }}
        features={['More cards', 'Every source']}
        onChoose={args.onChoose}
      />
    </div>
  ),
});

export const Choose = meta.story({
  render: (args) => (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: 18, maxWidth: 560 }}>
      <PlanCard
        plan="free"
        price={{ amount: '0', currency: '€' }}
        features={['100 cards a month', '2 sources']}
        current
        onChoose={args.onChoose}
      />
      <PlanCard
        plan="plus"
        price={{ amount: 'X', currency: '€', period: 'a month', taxNote: 'Includes VAT' }}
        features={['More cards', 'Every source']}
        onChoose={args.onChoose}
      />
    </div>
  ),
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Get Plus' }));
    await expect(args.onChoose).toHaveBeenCalledWith('plus');
  },
});
