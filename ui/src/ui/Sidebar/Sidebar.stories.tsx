import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Sidebar, type SidebarSource } from './Sidebar';

const SOURCES: SidebarSource[] = [
  { id: 'zotero', name: 'Zotero', status: 'lost' },
  { id: 'readwise', name: 'Readwise', status: 'synced' },
];

const meta = preview.meta({
  title: 'Navigation/Sidebar',
  component: Sidebar,
  args: {
    active: 'today',
    sources: SOURCES,
    usage: { used: 64, total: 100 },
    due: 24,
    onNavigate: fn(),
  },
});

export const Full = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
});

export const Narrow = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  args: { collapsed: true },
});

export const SettingsList = meta.story({
  tags: ['vrt-light'],
  args: {
    active: 'settings',
    usage: undefined,
    settingsGroups: [
      {
        title: 'Languages',
        items: [
          { id: 'decks', label: 'Decks & details', active: true },
          { id: 'audio', label: 'Audio (TTS)' },
        ],
      },
      {
        title: 'Generation',
        items: [
          { id: 'models', label: 'Models' },
          { id: 'prompts', label: 'Prompts' },
        ],
      },
    ],
  },
});

export const FoldSources = meta.story({
  play: async ({ canvas, userEvent }) => {
    const toggle = canvas.getByRole('button', { name: 'Sources' });
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await userEvent.click(toggle);
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(canvas.getByText('1 needs a look')).toBeInTheDocument();
  },
});
