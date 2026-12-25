import { useState } from 'react';
import { expect, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Breadcrumb, type BreadcrumbItem } from './Breadcrumb';

const siblings: BreadcrumbItem[] = [
  { label: 'Zotero', href: '#settings/sources/zotero' },
  { label: 'Readwise', href: '#settings/sources/readwise' },
  { label: 'Kindle', href: '#settings/sources/kindle' },
];

const meta = preview.meta({
  title: 'Navigation/Breadcrumb',
  component: Breadcrumb,
  args: {
    items: [
      { label: 'Settings', href: '#settings' },
      { label: 'Sources', href: '#settings/sources' },
      { label: 'Zotero', href: '#settings/sources/zotero' },
    ],
    siblings,
  },
});

export const Default = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
});

export const SwitchSource = meta.story({
  render: () => {
    const [current, setCurrent] = useState<BreadcrumbItem>(siblings[0]);
    const [visited, setVisited] = useState<string>('');
    return (
      <div>
        <Breadcrumb
          items={[
            { label: 'Settings', href: '#settings' },
            { label: 'Sources', href: '#settings/sources' },
            current,
          ]}
          siblings={siblings}
          onNavigate={(href, item) => {
            setCurrent(item);
            setVisited(href);
          }}
        />
        {visited && <p data-testid="visited">{visited}</p>}
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const trigger = canvas.getByRole('button', { name: 'Zotero' });
    await userEvent.click(trigger);
    const readwise = await waitFor(() => {
      const items = Array.from(document.querySelectorAll('[role="menuitemradio"]'));
      const found = items.find((el) => el.textContent?.includes('Readwise'));
      expect(found).toBeTruthy();
      return found as HTMLElement;
    });
    await userEvent.click(readwise);
    await expect(canvas.getByRole('button', { name: 'Readwise' })).toHaveAttribute(
      'aria-current',
      'page',
    );
    await expect(canvas.getByTestId('visited')).toHaveTextContent('#settings/sources/readwise');
  },
});
