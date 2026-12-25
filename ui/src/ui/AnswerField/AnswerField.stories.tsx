import { useState } from 'react';
import { expect, fireEvent, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { AnswerField } from './AnswerField';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 24, maxWidth: 600 };

const meta = preview.meta({
  title: 'Learning/AnswerField',
  component: AnswerField,
  args: { value: '', lang: 'fr', onChange: fn(), onCheck: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-contrast'],
  parameters: {
    pseudo: {
      focusWithin: '[data-state="focus"] div',
    },
  },
  render: (args) => (
    <div style={col}>
      <div data-state="focus">
        <AnswerField value="" lang="fr" mic="ready" onChange={args.onChange} onCheck={args.onCheck} />
      </div>
      <AnswerField value="" lang="fr" mic="listening" onChange={args.onChange} onCheck={args.onCheck} />
      <AnswerField value="" lang="fr" mic="blocked" onChange={args.onChange} onCheck={args.onCheck} />
    </div>
  ),
});

export const Letters = meta.story({
  tags: ['vrt-light', 'vrt-rtl'],
  render: (args) => (
    <div style={col}>
      <AnswerField value="" lang="fr" mic="off" onChange={args.onChange} onCheck={args.onCheck} />
      <AnswerField value="" lang="pl" mic="off" onChange={args.onChange} onCheck={args.onCheck} />
      <AnswerField value="" lang="ar" mic="off" onChange={args.onChange} onCheck={args.onCheck} />
    </div>
  ),
});

export const TypeAndCheck = meta.story({
  render: (args) => {
    const [val, setVal] = useState('');
    return (
      <div style={col}>
        <AnswerField value={val} lang="fr" autoFocus onChange={setVal} onCheck={args.onCheck} />
      </div>
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    const input = canvas.getByRole('textbox', { name: 'Answer' });
    await expect(input).toHaveFocus();
    await expect(input).toHaveAttribute('autocomplete', 'off');
    await expect(input).toHaveAttribute('spellcheck', 'false');
    await userEvent.type(input, 'bouleversé{Enter}');
    await expect(args.onCheck).toHaveBeenCalledTimes(1);
    await expect(args.onCheck).toHaveBeenCalledWith('bouleversé');
  },
});

export const InsertLetter = meta.story({
  render: (args) => {
    const [val, setVal] = useState('');
    return (
      <div style={col}>
        <AnswerField value={val} lang="fr" onChange={setVal} onCheck={args.onCheck} />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByRole('textbox', { name: 'Answer' }) as HTMLInputElement;
    await userEvent.type(input, 'ce');
    input.setSelectionRange(1, 1);
    await userEvent.click(canvas.getByRole('button', { name: 'Insert ç' }));
    await expect(input).toHaveValue('cçe');
    await expect(input).toHaveFocus();
  },
});

export const Composing = meta.story({
  render: (args) => {
    const [val, setVal] = useState('木');
    return (
      <div style={col}>
        <AnswerField value={val} lang="ja" onChange={setVal} onCheck={args.onCheck} />
      </div>
    );
  },
  play: async ({ canvas, args }) => {
    const input = canvas.getByRole('textbox', { name: 'Answer' });
    fireEvent.compositionStart(input);
    fireEvent.keyDown(input, { key: 'Enter', isComposing: true });
    await expect(args.onCheck).not.toHaveBeenCalled();
  },
});
