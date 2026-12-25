import { useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Combobox, type ComboboxOption } from './Combobox';

const LANGUAGES: ComboboxOption[] = [
  { id: 'pl', label: 'Polski (Polish)', keywords: 'Polish Polski' },
  { id: 'pt', label: 'Português (Portuguese)', keywords: 'Portuguese Portugues' },
  { id: 'pt-BR', label: 'Português, Brasil', keywords: 'Brazilian Portuguese' },
  { id: 'fr', label: 'Français (French)', keywords: 'French Francais' },
  { id: 'de', label: 'Deutsch (German)', keywords: 'German Deutsch' },
  { id: 'ja', label: '日本語 (Japanese)', keywords: 'Japanese Nihongo' },
  { id: 'ar', label: 'العربية (Arabic)', keywords: 'Arabic' },
];

const DECKS: ComboboxOption[] = [
  { id: 'books', label: 'From books', group: 'French' },
  { id: 'zotero', label: 'Zotero', group: 'French' },
  { id: 'articles', label: 'Articles', group: 'French' },
  { id: 'pl-main', label: 'Polish main', group: 'Polish' },
];

const meta = preview.meta({
  title: 'Inputs/Combobox',
  component: Combobox,
  args: {
    label: 'Language',
    options: LANGUAGES,
    value: 'pt',
    emptyText: (q) => `No language called "${q}". Check the spelling.`,
    onChange: fn(),
  },
});

export const Closed = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: (args) => (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 280px))', gap: 18 }}>
      <Combobox
        label="Language"
        options={LANGUAGES}
        value={null}
        placeholder="Pick a language"
        emptyText={args.emptyText}
        onChange={args.onChange as (v: string | null) => void}
      />
      <Combobox
        label="Language"
        options={LANGUAGES}
        value="pt"
        emptyText={args.emptyText}
        onChange={args.onChange as (v: string | null) => void}
      />
    </div>
  ),
});

export const OpenSingle = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone'],
  render: (args) => (
    <div style={{ maxWidth: 320, minHeight: 280 }}>
      <Combobox
        label="Language"
        options={LANGUAGES}
        value="pt"
        open
        initialQuery="po"
        totalCount={104}
        emptyText={args.emptyText}
        onChange={args.onChange as (v: string | null) => void}
      />
    </div>
  ),
});

export const OpenMultiple = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-compact'],
  render: () => (
    <div style={{ maxWidth: 320, minHeight: 340 }}>
      <Combobox
        label="Decks"
        placeholder="Search decks"
        multiple
        open
        options={DECKS}
        value={['books', 'zotero']}
        emptyText={(q) => `No deck called "${q}".`}
        onChange={fn()}
      />
    </div>
  ),
});

export const NothingFound = meta.story({
  tags: ['vrt-light'],
  render: (args) => (
    <div style={{ maxWidth: 320, minHeight: 160 }}>
      <Combobox
        label="Language"
        options={LANGUAGES}
        value={null}
        open
        initialQuery="poo"
        emptyText={args.emptyText}
        onChange={args.onChange as (v: string | null) => void}
      />
    </div>
  ),
});

export const PickWithKeyboard = meta.story({
  render: (args) => {
    const [val, setVal] = useState<string | null>(null);
    return (
      <div style={{ maxWidth: 320 }}>
        <Combobox
          label="Language"
          options={LANGUAGES}
          value={val}
          emptyText={args.emptyText}
          onChange={(next) => {
            setVal(next);
            (args.onChange as (v: string | null) => void)(next);
          }}
        />
        <span data-testid="selected-value">{val ?? 'none'}</span>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByRole('combobox', { name: 'Language' });
    await userEvent.click(input);
    await userEvent.type(input, 'pol');
    await userEvent.keyboard('{ArrowDown}');
    await userEvent.keyboard('{Enter}');
    await waitFor(() => {
      expect(canvas.getByTestId('selected-value')).toHaveTextContent('pl');
    });
    await expect(input).toHaveFocus();
  },
});

export const PickSeveral = meta.story({
  render: () => {
    const [val, setVal] = useState<string[]>([]);
    const onChange = fn((next: string[]) => setVal(next));
    return (
      <div style={{ maxWidth: 320 }}>
        <Combobox
          label="Decks"
          placeholder="Search decks"
          multiple
          options={DECKS}
          value={val}
          emptyText={(q) => `No deck called "${q}".`}
          onChange={onChange}
        />
        <span data-testid="multi-value">{val.join(',') || 'none'}</span>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByRole('combobox', { name: 'Decks' });
    await userEvent.click(input);
    await userEvent.keyboard('{ArrowDown}');
    await userEvent.keyboard(' ');
    await userEvent.keyboard('{ArrowDown}');
    await userEvent.keyboard(' ');
    await waitFor(() => {
      expect(canvas.getByTestId('multi-value')).toHaveTextContent('books,zotero');
    });
    const clearBtn = document.querySelector('button')
      ? Array.from(document.querySelectorAll('button')).find((b) => b.textContent === 'Clear')
      : null;
    expect(clearBtn).not.toBeNull();
    await userEvent.click(clearBtn!);
    await waitFor(() => {
      expect(canvas.getByTestId('multi-value')).toHaveTextContent('none');
    });
    await expect(document.querySelector('[role="listbox"]')).not.toBeNull();
  },
});
