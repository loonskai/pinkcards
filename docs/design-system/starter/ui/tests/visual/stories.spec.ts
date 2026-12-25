import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

// A story asks for pictures with tags: tags: ['vrt-light', 'vrt-dark', 'vrt-rtl']
const LOOKS = {
  light: { globals: 'theme:light', width: 1280 },
  dark: { globals: 'theme:dark', width: 1280 },
  phone: { globals: 'theme:light', width: 390 },
  rtl: { globals: 'theme:light;dir:rtl', width: 1280 },
  compact: { globals: 'theme:light;density:compact', width: 1280 },
  contrast: { globals: 'theme:dark;contrast:more', width: 1280 },
};

type Entry = { id: string; title: string; name: string; type: string; tags?: string[] };
const { entries } = JSON.parse(
  readFileSync(new URL('../../storybook-static/index.json', import.meta.url), 'utf8'),
) as { entries: Record<string, Entry> };

for (const story of Object.values(entries)) {
  if (story.type !== 'story') continue;
  for (const tag of story.tags ?? []) {
    if (!tag.startsWith('vrt-')) continue;
    const name = tag.slice(4);
    if (!(name in LOOKS)) throw new Error(`${story.id}: unknown look "${tag}"`);
    const look = LOOKS[name as keyof typeof LOOKS];

    test(`${story.title}/${story.name} ${name}`, async ({ page }) => {
      await page.setViewportSize({ width: look.width, height: 800 });
      await page.goto(`/iframe.html?id=${story.id}&viewMode=story&globals=${look.globals}`);
      await expect(page.locator('body')).toHaveClass(/sb-show-main/);
      await expect(page.locator('#storybook-root')).not.toBeEmpty();
      await page.evaluate(() => document.fonts.ready);
      await expect(page).toHaveScreenshot(`${story.id}-${name}.png`, { fullPage: true });
    });
  }
}
