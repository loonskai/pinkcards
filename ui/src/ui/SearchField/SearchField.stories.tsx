import { useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { SearchField, type SearchValue } from './SearchField';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 16, maxWidth: 600 };

const SUGGESTIONS = [
  { prefix: 'lang:', description: 'language of the card' },
  { prefix: 'source:', description: 'where the word came from' },
  { prefix: 'due:', description: 'today, week, later' },
];

const meta = preview.meta({
  title: 'Inputs/SearchField',
  component: SearchField,
  args: {
    value: { text: '', filters: [] },
    onChange: fn(),
    suggestions: SUGGESTIONS,
  },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone'],
  parameters: {
    pseudo: {
      focusWithin: '[data-state="focus"] > div > div',
    },
  },
  render: (args) => (
    <div style={col}>
      <SearchField value={{ text: '', filters: [] }} onChange={args.onChange} />
      <div data-state="focus">
        <SearchField value={{ text: 'boul', filters: [] }} onChange={args.onChange} />
      </div>
      <SearchField
        value={{
          text: 'mer',
          filters: [
            { key: 'lang', values: ['fr'], label: 'French' },
            { key: 'due', values: ['today'], label: 'Due' },
          ],
        }}
        onChange={args.onChange}
      />
    </div>
  ),
});

export const Suggestions = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: (args) => (
    <div style={col}>
      <SearchField
        value={{ text: '', filters: [] }}
        suggestions={SUGGESTIONS}
        suggestionsOpen
        onChange={args.onChange}
      />
    </div>
  ),
});

export const TypeAFilter = meta.story({
  render: (args) => {
    const [val, setVal] = useState<SearchValue>({ text: '', filters: [] });
    return (
      <div style={col}>
        <SearchField
          value={val}
          resultCount={14}
          onChange={(next) => {
            setVal(next);
            args.onChange(next);
          }}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    const input = canvas.getByRole('textbox', { name: 'Search cards' });
    await userEvent.type(input, 'lang:fr mer');
    await expect(canvas.getByRole('button', { name: 'Remove filter French' })).toBeInTheDocument();
    await expect(input).toHaveValue('mer');
    await waitFor(() => {
      expect(args.onChange).toHaveBeenCalledTimes(1);
    });
    await expect(canvas.getByRole('status')).toHaveTextContent('14 results');
  },
});

export const RemoveWithBackspace = meta.story({
  render: (args) => {
    const [val, setVal] = useState<SearchValue>({
      text: 'mer',
      filters: [
        { key: 'lang', values: ['fr'], label: 'French' },
        { key: 'due', values: ['today'], label: 'Due' },
      ],
    });
    return (
      <div style={col}>
        <SearchField
          value={val}
          debounceMs={20}
          onChange={(next) => {
            setVal(next);
            args.onChange(next);
          }}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByRole('textbox', { name: 'Search cards' });
    await userEvent.clear(input);
    await userEvent.keyboard('{Backspace}');
    await expect(canvas.queryByRole('button', { name: 'Remove filter Due' })).not.toBeInTheDocument();
    await expect(input).toHaveFocus();
  },
});
