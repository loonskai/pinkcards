import { expect, fn } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { AnswerDiff } from './AnswerDiff';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 16, maxWidth: 600 };

const meta = preview.meta({
  title: 'Learning/AnswerDiff',
  component: AnswerDiff,
  args: { given: 'bouleversé', expected: 'bouleversé', result: 'right' },
});

export const Results = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-rtl', 'vrt-contrast'],
  render: () => (
    <div style={col}>
      <AnswerDiff given="bouleversé" expected="bouleversé" result="right" />
      <AnswerDiff
        given="bouleverse"
        expected="bouleversé"
        result="almost"
        note="Watch the accent"
      />
      <AnswerDiff
        given="rentré"
        expected="bouleversé"
        result="wrong"
        onDispute={fn()}
      />
    </div>
  ),
});

export const Announces = meta.story({
  args: { given: 'bouleverse', expected: 'bouleversé', result: 'almost', note: 'Watch the accent' },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole('status')).toHaveTextContent('Almost. The word is bouleversé');
  },
});
