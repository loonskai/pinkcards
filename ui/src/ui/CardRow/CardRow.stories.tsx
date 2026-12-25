import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { CardRow, type CardRowData, type CardStatus } from './CardRow';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 12, maxWidth: 640 };

const meta = preview.meta({
  title: 'Data/CardRow',
  component: CardRow,
  args: {
    card: {
      word: 'bouleverser',
      translation: 'to turn upside down',
      language: 'fr',
      source: 'Zotero',
      status: 'sent',
    },
    selectable: true,
    onOpen: fn(),
    onUndo: fn(),
  },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      hover: '[role="list"] > [role="listitem"]:nth-child(2)',
    },
  },
  render: (args) => (
    <div style={col} role="list">
      <CardRow
        card={{ word: 'bouleverser', translation: 'to turn upside down', language: 'fr', source: 'Zotero', status: 'sent' }}
        selectable
        onOpen={args.onOpen}
        onUndo={args.onUndo}
      />
      <CardRow
        card={{ word: 'rentrer', translation: 'to go back home', language: 'fr', source: 'Books', status: 'unsupported' }}
        selectable
        onOpen={args.onOpen}
        onUndo={args.onUndo}
      />
      <CardRow
        card={{ word: 'dépaysement', translation: 'feeling of being elsewhere', language: 'fr', source: 'Zotero', status: 'generated' }}
        selectable
        selected
        onOpen={args.onOpen}
        onUndo={args.onUndo}
      />
      <CardRow
        card={{ word: 'flâner', translation: 'to stroll', language: 'fr', source: 'Zotero', status: 'sent' }}
        deleted
        onOpen={args.onOpen}
        onUndo={args.onUndo}
      />
    </div>
  ),
});

export const Statuses = meta.story({
  tags: ['vrt-light', 'vrt-compact'],
  render: (args) => {
    const statuses: CardStatus[] = [
      'generated',
      'approved',
      'sent',
      'exported',
      'failed',
      'rejected',
      'unsupported',
    ];
    return (
      <div style={col} role="list">
        {statuses.map((status) => (
          <CardRow
            key={status}
            card={{ word: 'bouleverser', translation: 'to turn upside down', language: 'fr', source: 'Zotero', status }}
            onOpen={args.onOpen}
            onUndo={args.onUndo}
          />
        ))}
      </div>
    );
  },
});

export const LongWords = meta.story({
  tags: ['vrt-light', 'vrt-phone'],
  render: (args) => (
    <div style={col} role="list">
      <CardRow
        card={{
          word: 'Sehenswürdigkeiten',
          translation: 'places of interest and historic sights worth visiting in a city',
          language: 'de',
          source: 'Kindle',
          status: 'sent',
        }}
        onOpen={args.onOpen}
        onUndo={args.onUndo}
      />
      <CardRow
        card={{
          word: '木漏れ日',
          translation: 'sunlight filtering through leaves of trees in the afternoon',
          language: 'ja',
          source: 'Zotero',
          status: 'generated',
        }}
        onOpen={args.onOpen}
        onUndo={args.onUndo}
      />
    </div>
  ),
});

export const DeleteAndUndo = meta.story({
  render: () => {
    const [deleted, setDeleted] = useState(false);
    const card: CardRowData = {
      word: 'flâner',
      translation: 'to stroll',
      language: 'fr',
      source: 'Zotero',
      status: 'sent',
    };
    return (
      <div style={col}>
        <div role="list">
          {deleted ? (
            <CardRow card={card} deleted onOpen={() => {}} onUndo={() => setDeleted(false)} />
          ) : (
            <CardRow card={card} onOpen={() => {}} onUndo={() => {}} />
          )}
        </div>
        <div>
          <Button variant="danger-quiet" size="sm" onClick={() => setDeleted(true)}>
            Delete
          </Button>
        </div>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByText('flâner')).toHaveAttribute('lang', 'fr');
    await userEvent.click(canvas.getByRole('button', { name: 'Delete' }));
    const undoBtn = canvas.getByRole('button', { name: 'Undo' });
    await expect(undoBtn).toBeInTheDocument();
    const deletedRow = undoBtn.closest('[tabindex="0"]') as HTMLElement;
    deletedRow.focus();
    await userEvent.keyboard('{Control>}z{/Control}');
    await expect(canvas.getByText('flâner')).toBeInTheDocument();
  },
});

export const SelectRange = meta.story({
  render: () => {
    const words = ['apaiser', 'bouleverser', 'dépaysement', 'flâner', 'rentrer', 'savourer'];
    const [selected, setSelected] = useState<Set<number>>(new Set());
    const [lastIdx, setLastIdx] = useState<number | null>(null);

    function handleSelect(index: number, next: boolean, shiftKey: boolean) {
      setSelected((prev) => {
        const copy = new Set(prev);
        if (shiftKey && lastIdx !== null) {
          const [start, end] = index < lastIdx ? [index, lastIdx] : [lastIdx, index];
          for (let i = start; i <= end; i++) {
            copy.add(i);
          }
        } else if (next) {
          copy.add(index);
        } else {
          copy.delete(index);
        }
        return copy;
      });
      setLastIdx(index);
    }

    return (
      <div style={col}>
        <div role="status" aria-live="polite">
          {selected.size > 0 ? `${selected.size} chosen` : ''}
        </div>
        <div role="list" style={col}>
          {words.map((word, index) => (
            <CardRow
              key={word}
              card={{ word, translation: 'sample meaning', language: 'fr', source: 'Zotero', status: 'generated' }}
              selectable
              selected={selected.has(index)}
              onSelect={(next, shift) => handleSelect(index, next, shift)}
              onOpen={() => {}}
              onUndo={() => {}}
            />
          ))}
        </div>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const items = canvas.getAllByRole('listitem');
    items[1].focus();
    await userEvent.keyboard(' ');
    items[4].focus();
    await userEvent.keyboard('{Shift>} {/Shift}');
    await expect(canvas.getByRole('status')).toHaveTextContent('4 chosen');
  },
});
