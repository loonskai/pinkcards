import { useRef, useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { EmptyState } from './EmptyState';

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(auto-fit, minmax(240px, 1fr))',
  gap: 18,
  maxWidth: 840,
};

const meta = preview.meta({
  title: 'Feedback/EmptyState',
  component: EmptyState,
  args: {
    title: 'No cards yet',
    text: 'Paste a few words and see your first sentences.',
    action: { label: 'Add words', onClick: fn() },
    pose: 'catching',
  },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
  render: () => (
    <div style={grid}>
      <EmptyState
        pose="catching"
        title="No cards yet"
        text="Paste a few words and see your first sentences."
        action={{ label: 'Add words', variant: 'primary', onClick: fn() }}
      />
      <EmptyState
        pose="cosy"
        title="Done for today"
        text="Next cards tomorrow at 08:00."
        action={{ label: 'Practise more', variant: 'secondary', onClick: fn() }}
      />
      <EmptyState
        pose="looking"
        title="Nothing matches"
        text="No cards match these filters."
        action={{ label: 'Clear filters', variant: 'secondary', onClick: fn() }}
      />
    </div>
  ),
});

export const ClearFilters = meta.story({
  render: () => {
    const [filtered, setFiltered] = useState(true);
    const listRef = useRef<HTMLUListElement | null>(null);
    return (
      <div>
        {filtered ? (
          <EmptyState
            pose="looking"
            title="Nothing matches"
            text="No cards match these filters."
            action={{
              label: 'Clear filters',
              variant: 'secondary',
              onClick: () => {
                setFiltered(false);
                queueMicrotask(() => listRef.current?.focus());
              },
            }}
          />
        ) : (
          <ul ref={listRef} tabIndex={-1} aria-label="Cards">
            <li>rentrer</li>
            <li>bouleverser</li>
          </ul>
        )}
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Clear filters' }));
    const list = canvas.getByRole('list', { name: 'Cards' });
    await expect(list).toBeInTheDocument();
    await expect(list).toHaveFocus();
  },
});
