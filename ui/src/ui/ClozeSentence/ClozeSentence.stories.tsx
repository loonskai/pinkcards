import { useState } from 'react';
import { expect } from 'storybook/test';
import preview from '../../../.storybook/preview';
import { Button } from '../Button/Button';
import { ClozeSentence } from './ClozeSentence';

const col = { display: 'flex', flexDirection: 'column' as const, gap: 24, maxWidth: 640 };

const meta = preview.meta({
  title: 'Learning/ClozeSentence',
  component: ClozeSentence,
  args: {
    before: "Cette nouvelle l’a ",
    after: '.',
    answer: 'bouleversé',
    lang: 'fr',
  },
});

export const Question = meta.story({
  tags: ['vrt-light', 'vrt-dark', 'vrt-phone', 'vrt-contrast'],
});

export const Revealed = meta.story({
  tags: ['vrt-light', 'vrt-dark'],
  render: () => (
    <div style={col}>
      <ClozeSentence
        before="Cette nouvelle l’a "
        after="."
        answer="bouleversé"
        lang="fr"
        revealed
        translation="This news turned everything upside down for them."
      />
    </div>
  ),
});

export const Scripts = meta.story({
  tags: ['vrt-light', 'vrt-rtl'],
  render: () => (
    <div style={col}>
      <ClozeSentence
        before="森の中を歩くと、"
        after="が地面に揺れていた。"
        answer="木漏れ日"
        lang="ja"
      />
      <ClozeSentence
        before="هذا الخبر "
        after=" تماماً."
        answer="أدهشه"
        lang="ar"
      />
    </div>
  ),
});

export const AnswerIsHidden = meta.story({
  play: async ({ canvas, canvasElement }) => {
    await expect(canvasElement.innerHTML).not.toContain('bouleversé');
    await expect(canvas.getByRole('img', { name: 'blank' })).toBeInTheDocument();
  },
});

export const NoJump = meta.story({
  render: () => {
    const [revealed, setRevealed] = useState(false);
    return (
      <div style={col}>
        {revealed ? (
          <ClozeSentence
            before="Cette nouvelle l’a "
            after="."
            answer="bouleversé"
            lang="fr"
            revealed
            translation="This news turned everything upside down for them."
          />
        ) : (
          <ClozeSentence
            before="Cette nouvelle l’a "
            after="."
            answer="bouleversé"
            lang="fr"
          />
        )}
        <div>
          <Button onClick={() => setRevealed(true)}>Reveal</Button>
        </div>
      </div>
    );
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    const sentence = canvasElement.querySelector('p[lang="fr"]')!;
    const topBefore = sentence.getBoundingClientRect().top;
    await userEvent.click(canvas.getByRole('button', { name: 'Reveal' }));
    const topAfter = canvasElement.querySelector('p[lang="fr"]')!.getBoundingClientRect().top;
    await expect(Math.abs(topAfter - topBefore)).toBeLessThanOrEqual(1);
  },
});
