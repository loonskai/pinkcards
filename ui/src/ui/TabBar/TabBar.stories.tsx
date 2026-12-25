import { useState } from 'react';
import { expect } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { TabBar, type TabBarId } from './TabBar';

const meta = preview.meta({
  title: 'Navigation/TabBar',
  component: TabBar,
  args: {
    active: 'today',
    due: 0,
  },
});

export const Phone = meta.story({
  tags: ['vrt-dark', 'vrt-phone', 'vrt-rtl', 'vrt-contrast'],
  args: {
    active: 'today',
    due: 6,
  },
});

export const LongText = meta.story({
  tags: ['vrt-phone'],
  args: {
    active: 'today',
    due: 4,
    labels: {
      today: 'Heute',
      review: 'Wiederholen',
      add: 'Hinzufügen',
      cards: 'Karten',
      settings: 'Einstellungen',
    },
  },
});

export const GoTo = meta.story({
  render: () => {
    const [active, setActive] = useState<TabBarId>('today');
    return <TabBar active={active} due={5} onSelect={setActive} />;
  },
  play: async ({ canvas, userEvent }) => {
    const links = canvas.getAllByRole('link');
    await expect(links).toHaveLength(5);
    for (const link of links) {
      const rect = link.getBoundingClientRect();
      await expect(rect.width).toBeGreaterThanOrEqual(44);
      await expect(rect.height).toBeGreaterThanOrEqual(52);
    }

    const cardsLink = canvas.getByRole('link', { name: 'Cards' });
    await userEvent.click(cardsLink);
    await expect(cardsLink).toHaveAttribute('aria-current', 'page');

    const currentLinks = links.filter((el) => el.getAttribute('aria-current') === 'page');
    await expect(currentLinks).toHaveLength(1);
  },
});
