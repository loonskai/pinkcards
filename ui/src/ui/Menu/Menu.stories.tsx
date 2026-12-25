import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { IconButton } from '../IconButton/IconButton';
import { Menu } from './Menu';

const meta = preview.meta({
  title: 'Overlays/Menu',
  component: Menu,
  args: {
    trigger: <Button variant="secondary" icon="more" onClick={() => {}}>Actions</Button>,
    items: [
      { label: 'Play', icon: 'speaker', shortcut: 'P', onSelect: fn() },
      { label: 'Pause this card', icon: 'pause', onSelect: fn() },
      { label: 'Delete', icon: 'trash', danger: true, onSelect: fn() },
    ],
  },
});

export const Actions = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-contrast'],
  render: (args) => (
    <div style={{ minHeight: 220 }}>
      <Menu
        open
        label="Card"
        trigger={<Button variant="secondary" icon="more" onClick={() => {}}>Actions</Button>}
        items={args.items}
      />
    </div>
  ),
});

export const OneChoice = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl'],
  render: () => (
    <div style={{ minHeight: 220 }}>
      <Menu
        open
        label="Theme"
        choice="light"
        trigger={<Button variant="secondary" icon="sun" onClick={() => {}}>Theme</Button>}
        items={[
          { id: 'light', label: 'Light', icon: 'sun', onSelect: fn() },
          { id: 'dark', label: 'Dark', icon: 'moon', onSelect: fn() },
          { id: 'system', label: 'Same as device', icon: 'settings', onSelect: fn() },
        ]}
      />
    </div>
  ),
});

export const NoRoomBelow = meta.story({
  tags: ['vrt-light'],
  render: (args) => (
    <div style={{ minHeight: 720, display: 'flex', alignItems: 'flex-end' }}>
      <Menu
        open
        label="Card"
        trigger={<Button variant="secondary" icon="more" onClick={() => {}}>Actions</Button>}
        items={args.items}
      />
    </div>
  ),
});

export const Keyboard = meta.story({
  render: () => {
    const onDelete = fn();
    return (
      <Menu
        label="Card"
        trigger={<IconButton icon="more" label="Card actions" filled onClick={() => {}} />}
        items={[
          { label: 'Play', icon: 'speaker', shortcut: 'P', onSelect: fn() },
          { label: 'Pause this card', icon: 'pause', onSelect: fn() },
          { label: 'Delete', icon: 'trash', danger: true, onSelect: onDelete },
        ]}
      />
    );
  },
  play: async ({ canvas, userEvent }) => {
    const trigger = canvas.getByRole('button', { name: 'Card actions' });
    trigger.focus();
    await userEvent.keyboard('{Enter}');
    const delItem = await waitFor(() => {
      const el = document.querySelector('[role="menuitem"]:last-child');
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    await userEvent.keyboard('{ArrowDown}');
    await userEvent.keyboard('d');
    await expect(delItem).toHaveTextContent('Delete');
    await userEvent.keyboard('{Enter}');
    await waitFor(() => {
      expect(document.querySelector('[role="menu"]')).toBeNull();
    });
    await expect(trigger).toHaveFocus();
  },
});
