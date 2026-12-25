import { definePreview } from '@storybook/react-vite';
import addonA11y from '@storybook/addon-a11y';
import addonPseudoStates from 'storybook-addon-pseudo-states';
import '@fontsource-variable/inter/index.css';
import '@fontsource/fredoka/600.css';
import '../src/styles/tokens.css';

const frame = {
  background: 'var(--color-bg-page)',
  color: 'var(--color-text)',
  font: 'var(--text-ui)',
  minHeight: '100vh',
  boxSizing: 'border-box' as const,
  padding: 24,
};

export default definePreview({
  addons: [addonA11y(), addonPseudoStates()],
  parameters: { layout: 'fullscreen', a11y: { test: 'error' } },
  initialGlobals: { theme: 'light', contrast: 'normal', density: 'normal', dir: 'ltr' },
  globalTypes: {
    theme: { toolbar: { title: 'Theme', items: ['light', 'dark'], dynamicTitle: true } },
    contrast: { toolbar: { title: 'Contrast', items: ['normal', 'more'], dynamicTitle: true } },
    density: { toolbar: { title: 'Density', items: ['normal', 'compact'], dynamicTitle: true } },
    dir: { toolbar: { title: 'Direction', items: ['ltr', 'rtl'], dynamicTitle: true } },
  },
  decorators: [
    (Story, { globals }) => {
      // On <html>, so menus and dialogs drawn in a portal get the theme too.
      const root = document.documentElement;
      root.dataset.theme = globals.theme;
      root.dataset.contrast = globals.contrast;
      root.dataset.density = globals.density;
      root.dir = globals.dir;
      return <div style={frame}><Story /></div>;
    },
  ],
});
