import preview from '../../../.storybook/preview';
import { ICON_PATHS, Icon, type IconName } from './Icon';

const ALL_ICONS = Object.keys(ICON_PATHS) as IconName[];

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(auto-fill, minmax(120px, 1fr))',
  gap: 16,
  maxWidth: 760,
};

const tile = {
  display: 'flex',
  flexDirection: 'column' as const,
  alignItems: 'center',
  gap: 8,
  padding: 12,
  borderRadius: 'var(--radius-sm)',
  background: 'var(--color-bg-card)',
  font: 'var(--text-caption)',
  color: 'var(--color-text-muted)',
};

const meta = preview.meta({
  title: 'Foundations/Icon',
  component: Icon,
  args: { name: 'check' },
});

export const All = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: () => (
    <div style={grid}>
      {ALL_ICONS.map((name) => (
        <div key={name} style={tile}>
          <Icon name={name} size={20} />
          <span>{name}</span>
        </div>
      ))}
    </div>
  ),
});
