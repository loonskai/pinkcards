import { useEffect, useState } from 'react';
import { expect, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Skeleton } from './Skeleton';

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
  gap: 20,
  maxWidth: 640,
};

const meta = preview.meta({
  title: 'Feedback/Skeleton',
  component: Skeleton,
  args: { shape: 'text', delay: 0, still: true },
});

export const Shapes = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: () => (
    <div style={grid}>
      <Skeleton shape="text" delay={0} still />
      <Skeleton shape="row" delay={0} still />
      <Skeleton shape="card" delay={0} still />
      <Skeleton shape="tile" delay={0} still />
    </div>
  ),
});

export const FastLoad = meta.story({
  render: () => {
    const [loading, setLoading] = useState(true);
    useEffect(() => {
      const timer = setTimeout(() => setLoading(false), 120);
      return () => clearTimeout(timer);
    }, []);
    return (
      <div>
        <Skeleton shape="row" loading={loading} delay={300} />
        {!loading && <p>Loaded 34 cards</p>}
      </div>
    );
  },
  play: async ({ canvas }) => {
    await expect(canvas.queryByRole('status')).not.toBeInTheDocument();
    await waitFor(() => {
      expect(canvas.getByText('Loaded 34 cards')).toBeInTheDocument();
    });
    await expect(canvas.queryByRole('status')).not.toBeInTheDocument();
  },
});
