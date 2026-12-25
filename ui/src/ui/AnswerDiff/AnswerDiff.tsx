import { Button } from '../Button/Button';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './AnswerDiff.module.css';

export type AnswerResult = 'right' | 'almost' | 'wrong';

type DisputeProps =
  | { result: 'right'; onDispute?: never }
  | { result: 'almost' | 'wrong'; onDispute?: () => void };

export type AnswerDiffProps = DisputeProps & {
  given: string;
  expected: string;
  note?: string;
  className?: string;
};

type DiffPart = { kind: 'ok' | 'bad' | 'miss'; text: string };

function diffChars(given: string, expected: string): DiffPart[] {
  const a = Array.from(given);
  const b = Array.from(expected);
  const m = a.length;
  const n = b.length;
  const dp: number[][] = Array.from({ length: m + 1 }, () => Array(n + 1).fill(0));
  for (let i = m - 1; i >= 0; i--) {
    for (let j = n - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? 1 + dp[i + 1][j + 1] : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const parts: DiffPart[] = [];
  const push = (kind: DiffPart['kind'], ch: string) => {
    const last = parts[parts.length - 1];
    if (last && last.kind === kind) last.text += ch;
    else parts.push({ kind, text: ch });
  };
  let i = 0;
  let j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      push('ok', a[i]);
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      push('bad', a[i]);
      i++;
    } else {
      push('miss', b[j]);
      j++;
    }
  }
  while (i < m) push('bad', a[i++]);
  while (j < n) push('miss', b[j++]);
  return parts;
}

const META: Record<AnswerResult, { heading: string; spoken: string; icon: IconName; tone: string }> = {
  right: { heading: 'Right', spoken: 'Right', icon: 'check', tone: 'success' },
  almost: { heading: 'Almost', spoken: 'Almost', icon: 'info', tone: 'warning' },
  wrong: { heading: 'Not this one', spoken: 'Not this one', icon: 'close', tone: 'error' },
};

export function AnswerDiff({ given, expected, result, note, onDispute, className }: AnswerDiffProps) {
  const meta = META[result];
  const title = note ? `${meta.heading}. ${note}` : meta.heading;
  const parts = result === 'almost' ? diffChars(given, expected) : null;

  return (
    <div className={[styles.row, className ?? ''].filter(Boolean).join(' ')}>
      <span className={`${styles.mark} ${styles[meta.tone]}`} aria-hidden="true">
        <Icon name={meta.icon} size={16} strokeWidth={2.6} />
      </span>
      <div className={styles.body}>
        <div className={styles.title}>{title}</div>
        <div className={styles.diff} aria-hidden="true">
          {result === 'right' && <span className={styles.ok}>{expected}</span>}
          {result === 'almost' &&
            parts?.map((p, idx) => (
              <span key={idx} className={styles[p.kind]}>
                {p.text}
              </span>
            ))}
          {result === 'wrong' && (
            <>
              <span className={styles.bad}>{given}</span>{' '}
              <span className={styles.miss}>{expected}</span>
            </>
          )}
        </div>
        <span role="status" aria-live="polite" className={styles.srOnly}>
          {`${meta.spoken}. The word is ${expected}`}
        </span>
      </div>
      {result !== 'right' && onDispute && (
        <Button variant="ghost" size="sm" onClick={onDispute}>
          My answer fits too
        </Button>
      )}
    </div>
  );
}
