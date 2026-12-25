import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from './Button';

const VARIANTS = ['primary', 'secondary', 'ghost', 'danger', 'danger-quiet'] as const;
const STATES = ['default', 'hover', 'focus', 'pressed'] as const;
const grid = { display: 'grid', gridTemplateColumns: 'repeat(5, max-content)', gap: 20 };
const row = { display: 'flex', alignItems: 'center', gap: 20 };

const meta = preview.meta({
  title: 'Actions/Button',
  component: Button,
  args: { children: 'Make cards', onClick: fn() },
});

// Pictures: every kind in every state, on one page.
export const Variants = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-contrast'],
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"] button', '[data-state="pressed"] button'],
      focusVisible: '[data-state="focus"] button',
      active: '[data-state="pressed"] button',
    },
  },
  render: (args) => (
    <div style={grid}>
      {STATES.map((state) => VARIANTS.map((variant) => (
        <span key={state + variant} data-state={state}>
          <Button {...args} variant={variant}>{variant}</Button>
        </span>
      )))}
      <Button {...args} blockedReason="Add a word first">Blocked</Button>
    </div>
  ),
});

export const Sizes = meta.story({
  tags: ['vrt-light', 'vrt-compact'],
  render: (args) => (
    <div style={row}>
      {(['sm', 'md', 'lg'] as const).map((size) => <Button key={size} {...args} size={size} />)}
    </div>
  ),
});

// Behaviour: no vrt tag, so no picture.
export const Click = meta.story({
  play: async ({ canvas, userEvent, args }) => {
    await userEvent.click(canvas.getByRole('button', { name: 'Make cards' }));
    await userEvent.keyboard('{Enter}');
    await userEvent.keyboard(' ');
    await expect(args.onClick).toHaveBeenCalledTimes(3);
  },
});

export const Blocked = meta.story({
  args: { blockedReason: 'Add a word first' },
  play: async ({ canvas, userEvent, args }) => {
    const button = canvas.getByRole('button');
    await userEvent.tab();
    await expect(button).toHaveFocus();
    await userEvent.click(button);
    await userEvent.keyboard('{Enter}');
    await expect(args.onClick).not.toHaveBeenCalled();
    await expect(button).toHaveAccessibleDescription('Add a word first');
  },
});
