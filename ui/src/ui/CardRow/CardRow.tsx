import { useRef, type KeyboardEvent } from 'react';
import { Button } from '../Button/Button';
import { Icon, type IconName } from '../Icon/Icon';
import { Tag } from '../Tag/Tag';
import styles from './CardRow.module.css';

export type CardStatus =
  | 'generated'
  | 'approved'
  | 'sent'
  | 'exported'
  | 'failed'
  | 'rejected'
  | 'unsupported';

export type CardRowData = {
  word: string;
  translation: string;
  language: string;
  source: string;
  status: CardStatus;
};

type DeletedOrSelected =
  | { deleted: true; selected?: false }
  | { deleted?: false; selected?: boolean };

export type CardRowProps = DeletedOrSelected & {
  card: CardRowData;
  selectable?: boolean;
  onOpen: () => void;
  onUndo: () => void;
  onSelect?: (selected: boolean, shiftKey: boolean) => void;
  className?: string;
};

const STATUS_META: Record<CardStatus, { label: string; icon: IconName; tone: string }> = {
  generated: { label: 'Ready', icon: 'cards', tone: 'info' },
  approved: { label: 'Approved', icon: 'check', tone: 'info' },
  sent: { label: 'In Anki', icon: 'check', tone: 'success' },
  exported: { label: 'Exported', icon: 'check', tone: 'success' },
  failed: { label: 'Failed', icon: 'close', tone: 'error' },
  rejected: { label: 'Rejected', icon: 'pause', tone: 'paused' },
  unsupported: { label: 'Needs a look', icon: 'warning', tone: 'warning' },
};

export function CardRow({
  card,
  selectable = false,
  selected = false,
  deleted = false,
  onOpen,
  onUndo,
  onSelect,
  className,
}: CardRowProps) {
  const rowRef = useRef<HTMLDivElement | null>(null);
  const statusInfo = STATUS_META[card.status];

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (deleted) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
        event.preventDefault();
        onUndo();
      }
      return;
    }

    if (event.key === 'Enter') {
      event.preventDefault();
      onOpen();
    } else if (event.key === ' ' && selectable && onSelect) {
      event.preventDefault();
      onSelect(!selected, event.shiftKey);
    }
  }

  if (deleted) {
    return (
      <div
        ref={rowRef}
        role="listitem"
        tabIndex={0}
        className={[styles.row, styles.gone, className ?? ''].filter(Boolean).join(' ')}
        onKeyDown={handleKeyDown}
      >
        <span className={styles.goneText}>Deleted &ldquo;{card.word}&rdquo;</span>
        <Button variant="ghost" size="sm" onClick={onUndo}>
          Undo
        </Button>
        <Tag kind="key">Ctrl Z</Tag>
      </div>
    );
  }

  return (
    <div
      ref={rowRef}
      role="listitem"
      tabIndex={0}
      className={[styles.row, selected ? styles.on : '', className ?? ''].filter(Boolean).join(' ')}
      onClick={onOpen}
      onKeyDown={handleKeyDown}
    >
      {selectable && (
        <button
          type="button"
          role="checkbox"
          aria-checked={selected}
          aria-label={`Select ${card.word}`}
          tabIndex={-1}
          className={`${styles.tick} ${selected ? styles.tickOn : ''}`}
          onClick={(e) => {
            e.stopPropagation();
            onSelect?.(!selected, e.shiftKey);
          }}
        >
          {selected && <Icon name="check" size={14} strokeWidth={3} />}
        </button>
      )}
      <span className={styles.text}>
        <b lang={card.language} className={styles.word}>
          {card.word}
        </b>{' '}
        <span className={styles.translation}>{card.translation}</span>
      </span>
      <span className={styles.meta}>
        <Tag kind="tag">{card.source}</Tag>
        <span className={`${styles.pill} ${styles[statusInfo.tone]}`}>
          <span className={styles.pillDot} aria-hidden="true">
            <Icon name={statusInfo.icon} size={11} strokeWidth={3} />
          </span>
          <span>{statusInfo.label}</span>
        </span>
      </span>
    </div>
  );
}
