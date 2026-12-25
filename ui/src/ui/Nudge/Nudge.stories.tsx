import { useRef, useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Nudge } from './Nudge';

const meta = preview.meta({
  title: 'Extension/Nudge',
  component: Nudge,
  args: {
    from: 'really shocked',
    to: { word: 'stunned', level: 'B2' },
    open: false,
    onUse: fn(),
    onLater: fn(),
  },
});

export const Closed = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: (args) => (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16, font: 'var(--text-body)' }}>
      <p style={{ margin: 0 }}>
        This news <Nudge {...args} open={false} /> me yesterday.
      </p>
      <p style={{ margin: 0 }} lang="ja">
        このニュースに{' '}
        <Nudge
          from="とても驚いた"
          to={{ word: '仰天した', level: 'N1' }}
          open={false}
          onUse={args.onUse}
          onLater={args.onLater}
        />{' '}
        。
      </p>
      <p style={{ margin: 0 }} lang="ar" dir="rtl">
        لقد{' '}
        <Nudge
          from="فاجأني كثيراً"
          to={{ word: 'أذهلني', level: 'B2' }}
          open={false}
          onUse={args.onUse}
          onLater={args.onLater}
        />{' '}
        هذا الخبر.
      </p>
    </div>
  ),
});

export const Open = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl'],
  render: (args) => (
    <div style={{ font: 'var(--text-body)', lineHeight: 1.8, minHeight: 180 }}>
      This news <Nudge {...args} open /> me yesterday.
    </div>
  ),
});

export const PageStyles = meta.story({
  tags: ['vrt-light'],
  render: (args) => (
    <div className="loud-host-page" style={{ minHeight: 180 }}>
      <style>{`
        .loud-host-page, .loud-host-page p, .loud-host-page button, .loud-host-page strong {
          font-family: "Comic Sans MS", cursive !important;
          color: var(--color-danger) !important;
          letter-spacing: 3px !important;
        }
        .loud-host-page button {
          background: var(--color-danger-tint) !important;
          border: 4px dashed var(--color-danger) !important;
          font: var(--text-display) !important;
        }
      `}</style>
      <div style={{ margin: '0 0 12px', font: 'var(--text-heading)' }}>
        Loud page CSS around <Nudge {...args} open />
      </div>
    </div>
  ),
});

export const UseTheWord = meta.story({
  render: (args) => {
    const [text, setText] = useState('This news really shocked me yesterday.');
    const [open, setOpen] = useState(true);
    const prevRef = useRef<string | null>(null);
    const inputRef = useRef<HTMLInputElement | null>(null);

    function handleUse() {
      args.onUse();
      const input = inputRef.current;
      const target = 'really shocked';
      const idx = text.indexOf(target);
      if (idx === -1) return;
      prevRef.current = text;
      const next = text.slice(0, idx) + 'stunned' + text.slice(idx + target.length);
      setText(next);
      setOpen(false);
      requestAnimationFrame(() => {
        if (input) {
          input.focus();
          const pos = idx + 'stunned'.length;
          input.setSelectionRange(pos, pos);
        }
      });
    }

    return (
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12, maxWidth: 420 }}>
        <input
          ref={inputRef}
          aria-label="Draft sentence"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && prevRef.current !== null) {
              e.preventDefault();
              setText(prevRef.current);
              prevRef.current = null;
            }
          }}
          style={{
            padding: '10px 12px',
            font: 'var(--text-body)',
            borderRadius: 'var(--radius-sm)',
            border: '1.5px solid var(--color-line-field)',
          }}
        />
        <Nudge
          from="really shocked"
          to={{ word: 'stunned', level: 'B2' }}
          open={open}
          onUse={handleUse}
          onLater={() => {
            args.onLater();
            setOpen(false);
            inputRef.current?.focus();
          }}
        />
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByRole('textbox', { name: 'Draft sentence' }) as HTMLInputElement;
    // Must not take focus while typing, and keeps text intact until Use is pressed.
    input.focus();
    await expect(input).toHaveFocus();
    await expect(input).toHaveValue('This news really shocked me yesterday.');

    // Must live in a shadow root.
    const host = document.querySelector('[data-nudge-host]');
    await expect(host?.shadowRoot).toBeTruthy();

    const useBtn = host!.shadowRoot!.querySelector('button.useBtn') as HTMLButtonElement;
    await expect(useBtn).toBeTruthy();
    await userEvent.click(useBtn);

    await expect(input).toHaveValue('This news stunned me yesterday.');
    await waitFor(() => {
      expect(input.selectionStart).toBe('This news stunned'.length);
    });

    await userEvent.keyboard('{Control>}z{/Control}');
    await expect(input).toHaveValue('This news really shocked me yesterday.');
  },
});
