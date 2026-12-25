import { useState } from 'react';
import { expect } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { ProgressBar } from './ProgressBar';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 20, maxWidth: 520 };

const meta = preview.meta({
  title: 'Feedback/ProgressBar',
  component: ProgressBar,
  args: { label: 'Making cards', value: 12, max: 34 },
});

export const Levels = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  render: () => (
    <div style={col}>
      <ProgressBar label="Starting" value={0} max={34} />
      <ProgressBar label="Making cards" value={12} max={34} />
      <ProgressBar label="Almost used up" kind="allowance" value={92} max={100} />
      <ProgressBar label="Used up" kind="allowance" value={100} max={100} />
    </div>
  ),
});

export const Updates = meta.story({
  render: () => {
    const [value, setValue] = useState(12);
    return (
      <div style={col}>
        <ProgressBar label="Making cards" value={value} max={34} />
        <div>
          <Button onClick={() => setValue(34)}>Finish</Button>
        </div>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const bar = canvas.getByRole('progressbar', { name: 'Making cards' });
    await expect(bar).toHaveAttribute('aria-valuenow', '12');
    await expect(canvas.getByText('12 of 34')).toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Finish' }));
    await expect(bar).toHaveAttribute('aria-valuenow', '34');
    await expect(canvas.getByText('34 of 34')).toBeInTheDocument();
  },
});
