import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { IconButton } from '../IconButton/IconButton';
import { Notifications, type NotificationItem } from './Notifications';

const sampleItems: NotificationItem[] = [
  {
    id: 'n1',
    kind: 'error',
    title: 'Zotero lost its connection',
    time: 'Today, 08:12',
    read: false,
    href: '#settings/sources/zotero',
  },
  {
    id: 'n2',
    kind: 'info',
    title: '3 syncs finished',
    time: 'Today, 07:40',
    read: false,
    href: '#cards',
  },
  {
    id: 'n3',
    kind: 'success',
    title: '34 cards pushed to Anki',
    time: 'Yesterday',
    read: true,
    href: '#cards',
  },
  {
    id: 'n4',
    kind: 'warn',
    title: '12 cards waiting for review',
    time: '2 days ago',
    read: true,
    href: '#review',
  },
  {
    id: 'n5',
    kind: 'success',
    title: 'Readwise connected',
    time: '4 days ago',
    read: true,
    href: '#settings/sources/readwise',
  },
];

const meta = preview.meta({
  title: 'Navigation/Notifications',
  component: Notifications,
  args: {
    items: sampleItems,
    onRead: fn(),
  },
});

export const List = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
  args: {
    items: sampleItems,
  },
});

export const Empty = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  args: {
    items: [],
  },
});

export const MarkAll = meta.story({
  render: (args) => {
    const [items, setItems] = useState<NotificationItem[]>(sampleItems);
    const unreadCount = items.filter((i) => !i.read).length;

    return (
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12, alignItems: 'flex-start' }}>
        <IconButton
          icon="bell"
          label="Notifications"
          count={unreadCount > 0 ? unreadCount : undefined}
          onClick={() => {}}
        />
        <Notifications
          items={items}
          onRead={(ids) => {
            args.onRead(ids);
            setItems((prev) =>
              prev.map((item) => (ids.includes(item.id) ? { ...item, read: true } : item)),
            );
          }}
          onNavigate={() => {}}
        />
      </div>
    );
  },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole('button', { name: 'Notifications, 2 new' })).toBeInTheDocument();
    await expect(canvas.getAllByText(/^New\./)).toHaveLength(2);
    await userEvent.click(canvas.getByRole('button', { name: 'Mark all read' }));
    await expect(canvas.queryByText(/^New\./)).not.toBeInTheDocument();
    await expect(canvas.getByRole('button', { name: 'Notifications' })).toBeInTheDocument();
    await expect(args.onRead).toHaveBeenCalledWith(['n1', 'n2']);
  },
});
