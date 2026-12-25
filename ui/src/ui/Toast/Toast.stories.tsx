import { expect, fn, waitFor } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Toast, ToastStack } from './Toast';

const grid = {
  display: 'grid',
  gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
  gap: 18,
  maxWidth: 720,
};

const meta = preview.meta({
  title: 'Feedback/Toast',
  component: Toast,
  args: { kind: 'success', title: '34 cards are in Anki', text: 'Deck: French', duration: 'stay' },
});

export const Kinds = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  render: () => (
    <div style={grid}>
      <Toast
        kind="success"
        title="34 cards are in Anki"
        text="Deck: French"
        action={{ label: 'Open deck', onClick: fn() }}
        duration="stay"
      />
      <Toast
        kind="info"
        title="Making 12 cards"
        text="You can keep working."
        duration="stay"
      />
      <Toast
        kind="warning"
        title="2 words were skipped"
        text="You already have them."
        action={{ label: 'Show them', onClick: fn() }}
        duration="stay"
      />
      <Toast
        kind="error"
        title="Anki is not open"
        text="Open Anki, then try again."
        action={{ label: 'Try again', onClick: fn() }}
      />
    </div>
  ),
});

export const Stack = meta.story({
  tags: ['vrt-light', 'vrt-phone'],
  render: () => (
    <ToastStack
      items={[
        { id: '1', kind: 'info', title: 'Syncing Readwise', text: 'Pulling highlights…', duration: 'stay' },
        { id: '2', kind: 'success', title: '34 cards are in Anki', text: 'Deck: French', duration: 'stay' },
        { id: '3', kind: 'warning', title: '2 words were skipped', text: 'You already have them.', duration: 'stay' },
        { id: '4', kind: 'error', title: 'Anki is not open', text: 'Open Anki, then try again.' },
      ]}
    />
  ),
});

export const LeavesByItself = meta.story({
  render: () => (
    <Toast kind="success" title="34 cards are in Anki" duration={100} />
  ),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole('status')).toHaveTextContent('34 cards are in Anki');
    await waitFor(() => {
      expect(canvas.queryByRole('status')).not.toBeInTheDocument();
    });
  },
});

export const PausesOnHover = meta.story({
  render: () => (
    <Toast kind="info" title="Making 12 cards" duration={300} />
  ),
  play: async ({ canvas, userEvent }) => {
    const toast = canvas.getByRole('status');
    await userEvent.hover(toast);
    await new Promise((r) => setTimeout(r, 450));
    await expect(canvas.getByRole('status')).toBeInTheDocument();
    await userEvent.unhover(toast);
    await waitFor(() => {
      expect(canvas.queryByRole('status')).not.toBeInTheDocument();
    });
  },
});

export const ErrorStays = meta.story({
  render: () => (
    <Toast kind="error" title="Anki is not open" text="Open Anki, then try again." />
  ),
  play: async ({ canvas, userEvent }) => {
    await new Promise((r) => setTimeout(r, 250));
    await expect(canvas.getByRole('alert')).toHaveTextContent('Anki is not open');
    await userEvent.click(canvas.getByRole('button', { name: 'Close' }));
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
});
