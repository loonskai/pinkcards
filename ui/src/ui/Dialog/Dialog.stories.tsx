import { useState } from 'react';
import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { Dialog } from './Dialog';

const meta = preview.meta({
  title: 'Overlays/Dialog',
  component: Dialog,
  args: {
    open: true,
    title: 'Delete 214 cards?',
    children: 'Your review history for them goes too. This cannot be undone.',
    confirmLabel: 'Delete 214 cards',
    cancelLabel: 'Keep them',
    kind: 'danger',
    typeToConfirm: 'delete',
    onConfirm: fn(),
    onCancel: fn(),
  },
});

export const Danger = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl', 'vrt-contrast'],
  args: { initialTyped: 'dele' },
});

export const Normal = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: (args) => (
    <Dialog
      open
      title="Reset all prompts?"
      confirmLabel="Reset prompts"
      cancelLabel="Keep mine"
      kind="normal"
      onConfirm={args.onConfirm}
      onCancel={args.onCancel}
    >
      Your edited card and notes prompts will go back to the defaults.
    </Dialog>
  ),
});

export const FocusTrap = meta.story({
  render: (args) => {
    const [open, setOpen] = useState(false);
    return (
      <div>
        <Button onClick={() => setOpen(true)}>Open dialog</Button>
        <Dialog
          open={open}
          title="Delete 4 cards?"
          confirmLabel="Delete 4 cards"
          cancelLabel="Keep them"
          kind="danger"
          onConfirm={() => {
            args.onConfirm();
            setOpen(false);
          }}
          onCancel={() => {
            args.onCancel();
            setOpen(false);
          }}
        >
          This cannot be undone.
        </Dialog>
      </div>
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Open dialog' }));
    const keepBtn = await canvas.findByRole('button', { name: 'Keep them' });
    await waitFor(() => {
      expect(keepBtn).toHaveFocus();
    });
    const dialog = canvas.getByRole('alertdialog');
    for (let i = 0; i < 5; i++) {
      await userEvent.tab();
      await expect(dialog.contains(document.activeElement)).toBe(true);
    }
  },
});

export const TypeToConfirm = meta.story({
  render: (args) => (
    <Dialog
      open
      title="Delete 214 cards?"
      confirmLabel="Delete 214 cards"
      cancelLabel="Keep them"
      kind="danger"
      typeToConfirm="delete"
      onConfirm={args.onConfirm}
      onCancel={args.onCancel}
    >
      Your review history for them goes too. This cannot be undone.
    </Dialog>
  ),
  play: async ({ canvas, userEvent, args }) => {
    const input = canvas.getByLabelText('Type delete to confirm');
    const confirmBtn = canvas.getByRole('button', { name: 'Delete 214 cards' });
    await userEvent.type(input, 'delet');
    await expect(confirmBtn).toHaveAttribute('aria-disabled', 'true');
    await userEvent.type(input, 'e');
    await expect(confirmBtn).not.toHaveAttribute('aria-disabled', 'true');
    await userEvent.dblClick(confirmBtn);
    await expect(args.onConfirm).toHaveBeenCalledTimes(1);
  },
});

export const EscapeCancels = meta.story({
  render: (args) => {
    const [open, setOpen] = useState(false);
    return (
      <div>
        <Button onClick={() => setOpen(true)}>Open dialog</Button>
        <Dialog
          open={open}
          title="Reset all prompts?"
          confirmLabel="Reset prompts"
          cancelLabel="Keep mine"
          kind="normal"
          onConfirm={() => setOpen(false)}
          onCancel={() => {
            args.onCancel();
            setOpen(false);
          }}
        >
          Your edited prompts will go back to the defaults.
        </Dialog>
      </div>
    );
  },
  play: async ({ canvas, userEvent, args }) => {
    const opener = canvas.getByRole('button', { name: 'Open dialog' });
    await userEvent.click(opener);
    await canvas.findByRole('dialog');
    await userEvent.keyboard('{Escape}');
    await expect(args.onCancel).toHaveBeenCalledTimes(1);
    await expect(opener).toHaveFocus();
  },
});
