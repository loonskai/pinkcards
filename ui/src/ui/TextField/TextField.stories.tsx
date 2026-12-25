import { useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { TextField } from './TextField';

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
  gap: 18,
  maxWidth: 640,
};
const col = { display: 'flex', flexDirection: 'column' as const, gap: 20, maxWidth: 520 };

const meta = preview.meta({
  title: 'Inputs/TextField',
  component: TextField,
  args: { label: 'Deck name', value: '', onChange: fn() },
});

export const States = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  parameters: {
    pseudo: {
      focusWithin: '[data-state="focus"] div',
    },
  },
  render: (args) => (
    <div style={grid}>
      <TextField
        label="Deck name"
        value=""
        placeholder="French from books"
        hint="You can change it later."
        onChange={args.onChange}
      />
      <div data-state="focus">
        <TextField label="Deck name" value="French" onChange={args.onChange} />
      </div>
      <TextField
        label="Email"
        kind="email"
        value="sam@example"
        error="Add the part after the dot, like .com"
        onChange={args.onChange}
      />
      <TextField
        label="Word"
        value="ordinateur"
        warning="You already have this word. You can still add it."
        onChange={args.onChange}
      />
      <TextField
        label="API address"
        value="https://api.example.com/v1"
        readOnly
        hint="Read only."
        onChange={args.onChange}
      />
      <TextField
        label="Key"
        kind="secret"
        value="wow_••••••••4f2a"
        hint="Shown once. Copy it now."
        onChange={args.onChange}
      />
    </div>
  ),
});

export const Multiline = meta.story({
  tags: ['vrt-light', 'vrt-compact'],
  render: (args) => (
    <div style={col}>
      <TextField
        label="Words, one per line"
        multiline
        rows={3}
        value={'rentrer\nbouleverser'}
        onChange={args.onChange}
      />
      <TextField
        label="Ten words"
        multiline
        rows={4}
        value={[
          'rentrer',
          'bouleverser',
          'apaiser',
          'démêler',
          'éblouir',
          'frémir',
          'jaillir',
          'murmurer',
          'pétiller',
          'savourer',
        ].join('\n')}
        onChange={args.onChange}
      />
    </div>
  ),
});

export const ValidateOnBlur = meta.story({
  render: () => {
    const [val, setVal] = useState('');
    return (
      <div style={col}>
        <TextField
          label="Email"
          kind="email"
          value={val}
          hint="We only send weekly summaries."
          validate={(v) =>
            /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v)
              ? undefined
              : 'Add the part after the dot, like .com'
          }
          onChange={setVal}
        />
        <button type="button">Next</button>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByLabelText('Email');
    await userEvent.type(input, 'sam@example');
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
    await expect(input).not.toHaveAttribute('aria-invalid', 'true');
    await userEvent.tab();
    await expect(canvas.getByRole('alert')).toHaveTextContent('Add the part after the dot, like .com');
    await expect(input).toHaveAttribute('aria-invalid', 'true');
    await expect(input).toHaveValue('sam@example');
    await userEvent.type(input, '.com');
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
    await expect(input).not.toHaveAttribute('aria-invalid', 'true');
  },
});

export const CopySecret = meta.story({
  render: () => {
    const copiedRef = { value: '' };
    return (
      <div style={col} data-copied="">
        <TextField
          label="Key"
          kind="secret"
          value="wow_secret_4f2a"
          copiedFor={100}
          onCopy={(v) => {
            copiedRef.value = v;
            document.documentElement.dataset.lastCopied = v;
          }}
          onChange={() => {}}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const copyBtn = canvas.getByRole('button', { name: 'Copy' });
    await userEvent.click(copyBtn);
    await expect(document.documentElement.dataset.lastCopied).toBe('wow_secret_4f2a');
    await expect(canvas.getByRole('button', { name: 'Copied' })).toHaveTextContent('Copied');
    await waitFor(() => {
      expect(canvas.getByRole('button', { name: 'Copy' })).toBeInTheDocument();
    });
  },
});
