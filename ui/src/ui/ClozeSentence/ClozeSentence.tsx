import styles from './ClozeSentence.module.css';

const RTL_LANGS = new Set(['ar', 'he', 'fa', 'ur', 'yi', 'ps', 'sd']);

function getDir(lang: string): 'rtl' | 'ltr' {
  const base = lang.toLowerCase().split('-')[0];
  return RTL_LANGS.has(base) ? 'rtl' : 'ltr';
}

type RevealProps =
  | { revealed: true; translation?: string; hint?: never }
  | { revealed?: false; translation?: never; hint?: string };

export type ClozeSentenceProps = RevealProps & {
  before: string;
  after: string;
  /** Never rendered in the DOM until revealed is true. */
  answer: string;
  lang: string;
  size?: 'default' | 'small';
  className?: string;
};

export function ClozeSentence({
  before,
  after,
  answer,
  lang,
  revealed = false,
  translation,
  hint,
  size = 'default',
  className,
}: ClozeSentenceProps) {
  const dir = getDir(lang);

  return (
    <div className={[styles.root, className ?? ''].filter(Boolean).join(' ')}>
      <p
        lang={lang}
        dir={dir}
        className={`${styles.cloze} ${size === 'small' ? styles.small : ''}`}
      >
        {before}
        {revealed ? (
          <span className={styles.filled}>{answer}</span>
        ) : (
          <span
            className={styles.blank}
            role="img"
            aria-label={hint ? `blank, starts with ${hint}` : 'blank'}
          >
            {hint ? <span className={styles.hint} aria-hidden="true">{hint}</span> : null}
          </span>
        )}
        {after}
      </p>
      {revealed && translation && (
        <p className={styles.translation}>{translation}</p>
      )}
    </div>
  );
}
