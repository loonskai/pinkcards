import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { TopBar, type ThemeChoice } from './TopBar';

const box = { maxWidth: 680 };

const meta = preview.meta({
  title: 'Navigation/TopBar',
  component: TopBar,
  args: {
    unread: 3,
    user: { name: 'Sam' },
    onNotificationsClick: fn(),
    onAccountClick: fn(),
  },
});

export const Default = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
  render: (args) => (
    <div style={box}>
      <TopBar {...args} />
    </div>
  ),
});

export const OpenTheme = meta.story({
  render: () => {
    const [theme, setTheme] = useState<ThemeChoice>('light');
    return (
      <div style={box}>
        <TopBar
          unread={3}
          user={{ name: 'Sam' }}
          theme={theme}
          onThemeChange={setTheme}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const bell = canvas.getByRole('button', { name: 'Notifications, 3 new' });
    await expect(bell).toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Theme: light' }));
    await userEvent.click(canvas.getByRole('menuitemradio', { name: 'Dark' }));
    await expect(document.documentElement.dataset.theme).toBe('dark');
    // Reset to light so subsequent tests stay clean
    document.documentElement.dataset.theme = 'light';
  },
});
