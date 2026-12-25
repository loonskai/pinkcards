import { useState } from 'react';
import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { TextField } from '../TextField/TextField';
import { SidePanel } from './SidePanel';

const meta = preview.meta({
  title: 'Overlays/SidePanel',
  component: SidePanel,
  args: {
    open: true,
    title: 'bouleverser',
    children: null,
    position: { index: 3, total: 26 },
    onMove: fn(),
    onClose: fn(),
  },
});

export const Card = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-rtl'],
  render: (args) => (
    <SidePanel {...args}>
      <TextField label="Translation" value="to turn upside down" onChange={() => {}} />
    </SidePanel>
  ),
});

export const Unsaved = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: (args) => (
    <SidePanel {...args} dirty askUnsaved onSave={fn()}>
      <TextField label="Translation" value="to turn upside down" onChange={() => {}} />
    </SidePanel>
  ),
});

export const CloseWithChange = meta.story({
  render: () => {
    const [open, setOpen] = useState(true);
    const [val, setVal] = useState('to turn upside down');
    const dirty = val !== 'to turn upside down';
    return (
      <SidePanel
        open={open}
        title="bouleverser"
        position={{ index: 3, total: 26 }}
        dirty={dirty}
        onSave={() => setOpen(false)}
        onClose={() => setOpen(false)}
      >
        <TextField label="Translation" value={val} onChange={setVal} />
      </SidePanel>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const input = canvas.getByLabelText('Translation');
    await userEvent.type(input, '!');
    await userEvent.keyboard('{Escape}');
    await expect(canvas.getByText('Save your change?')).toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Keep editing' }));
    await expect(canvas.queryByText('Save your change?')).not.toBeInTheDocument();
    await expect(input).toHaveValue('to turn upside down!');
  },
});

export const MoveThrough = meta.story({
  render: () => {
    const [index, setIndex] = useState(26);
    return (
      <SidePanel
        open
        title={`Card ${index}`}
        position={{ index, total: 26 }}
        onMove={(delta) => setIndex((i) => Math.min(26, Math.max(1, i + delta)))}
        onClose={() => {}}
      >
        <p>Card details</p>
      </SidePanel>
    );
  },
  play: async ({ canvas, userEvent }) => {
    const nextBtn = canvas.getByRole('button', { name: 'Next card' });
    await expect(nextBtn).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(nextBtn);
    await expect(canvas.getByRole('heading', { name: 'Card 26' })).toBeInTheDocument();
  },
});
