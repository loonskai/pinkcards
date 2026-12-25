import preview from '../../../.storybook/preview';
import { Tag } from './Tag';

const row = { display: 'flex', alignItems: 'center', gap: 16, flexWrap: 'wrap' as const };
const keys = { display: 'inline-flex', alignItems: 'center', gap: 6 };

const meta = preview.meta({
  title: 'Data/Tag',
  component: Tag,
  args: { children: 'Zotero' },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-contrast'],
  render: () => (
    <div style={row}>
      <Tag kind="tag">Zotero</Tag>
      <Tag kind="level">B2</Tag>
      <Tag kind="language">FR French</Tag>
      <span style={keys}>
        <Tag kind="key">Ctrl</Tag>
        <Tag kind="key">Z</Tag>
      </span>
    </div>
  ),
});
