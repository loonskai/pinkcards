import preview from '../../../.storybook/preview';
import { WALRUS_POSES, Walrus, type WalrusPose } from './Walrus';

const ALL_POSES = Object.keys(WALRUS_POSES) as WalrusPose[];

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(auto-fill, minmax(128px, 1fr))',
  gap: 16,
  maxWidth: 760,
};

const tile = {
  display: 'flex',
  flexDirection: 'column' as const,
  alignItems: 'center',
  gap: 8,
  padding: 12,
  borderRadius: 'var(--radius-md)',
  background: 'var(--color-bg-card)',
  font: 'var(--text-caption)',
  color: 'var(--color-text-muted)',
};

const meta = preview.meta({
  title: 'Brand/Walrus',
  component: Walrus,
  args: { pose: 'hello' },
});

export const AllPoses = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: () => (
    <div style={grid}>
      {ALL_POSES.map((pose) => (
        <div key={pose} style={tile}>
          <Walrus pose={pose} size={96} />
          <span>{pose}</span>
        </div>
      ))}
    </div>
  ),
});
