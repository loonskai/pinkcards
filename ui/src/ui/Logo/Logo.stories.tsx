import preview from '../../../.storybook/preview';
import { Logo } from './Logo';

const meta = preview.meta({
  title: 'Brand/Logo',
  component: Logo,
});

export const Lockup = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: () => <Logo />,
});

export const Icon = meta.story({
  tags: ['vrt-light'],
  render: () => <Logo iconOnly size={40} />,
});
