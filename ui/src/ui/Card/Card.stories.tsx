import preview from '../../../.storybook/preview';
import { Card } from './Card';

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
  gap: 18,
  maxWidth: 560,
};

const heading = {
  display: 'block',
  font: 'var(--text-heading)',
  letterSpacing: 'var(--tracking-heading)',
  marginBlockEnd: 'var(--space-2)',
};

const muted = {
  margin: 0,
  color: 'var(--color-text-muted)',
};

const meta = preview.meta({
  title: 'Data/Card',
  component: Card,
  args: { children: 'Card content' },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-compact', 'vrt-contrast'],
  render: () => (
    <div style={grid}>
      <Card title="Plain">
        <span style={heading}>Plain</span>
        <p style={muted}>For lists and settings.</p>
      </Card>
      <Card glow title="With light">
        <span style={heading}>With light</span>
        <p style={muted}>Only the first card on a page.</p>
      </Card>
    </div>
  ),
});
