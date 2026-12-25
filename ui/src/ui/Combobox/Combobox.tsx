import { Combobox as BaseCombobox } from '@base-ui/react/combobox';
import { useId, useMemo, useRef, useState } from 'react';
import { Button } from '../Button/Button';
import { Icon } from '../Icon/Icon';
import styles from './Combobox.module.css';

export type ComboboxOption = {
  id: string;
  label: string;
  /** Extra searchable keywords (e.g. English name alongside native name). */
  keywords?: string;
  group?: string;
};

type SingleOrMultipleProps =
  | {
      multiple?: false;
      value: string | null;
      onChange: (value: string | null) => void;
    }
  | {
      multiple: true;
      value: readonly string[];
      onChange: (value: string[]) => void;
    };

export type ComboboxProps = SingleOrMultipleProps & {
  options: readonly ComboboxOption[];
  label: string;
  placeholder?: string;
  emptyText: (query: string) => string;
  /** Controlled open state (e.g. for visual stories). */
  open?: boolean;
  /** Initial search query (e.g. for visual stories). */
  initialQuery?: string;
  /** Total count to display when options is a preview subset. */
  totalCount?: number;
  className?: string;
};

function normalize(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLowerCase();
}

export function Combobox({
  options,
  value,
  multiple = false,
  label,
  placeholder,
  emptyText,
  open: controlledOpen,
  initialQuery = '',
  totalCount,
  className,
  onChange,
}: ComboboxProps) {
  const labelId = useId();
  const boxRef = useRef<HTMLDivElement | null>(null);
  const [uncontrolledOpen, setUncontrolledOpen] = useState(false);
  const [query, setQuery] = useState(initialQuery);
  const highlightedRef = useRef<ComboboxOption | null>(null);

  if (import.meta.env.DEV && multiple && options.length < 4) {
    console.warn('Combobox: multiple with fewer than 4 options should use Checkbox.');
  }

  const isOpen = controlledOpen ?? uncontrolledOpen;
  const total = totalCount ?? options.length;
  const optionMap = useMemo(() => new Map(options.map((o) => [o.id, o])), [options]);

  const filtered = useMemo(() => {
    const q = normalize(query.trim());
    if (!q) return [...options];
    return options.filter((o) => {
      const hay = normalize(`${o.label} ${o.keywords ?? ''} ${o.id}`);
      return hay.includes(q);
    });
  }, [options, query]);

  const isSearching = query.trim().length > 0;
  const hasGroups = !isSearching && filtered.some((o) => Boolean(o.group));

  const grouped = useMemo(() => {
    if (!hasGroups) return null;
    const map = new Map<string, ComboboxOption[]>();
    for (const opt of filtered) {
      const g = opt.group ?? '';
      const arr = map.get(g) ?? [];
      arr.push(opt);
      map.set(g, arr);
    }
    return Array.from(map.entries());
  }, [filtered, hasGroups]);

  const selectedArray = multiple ? (value as readonly string[]) : [];
  const selectedSingle = !multiple ? (value as string | null) : null;
  const selectedOption = selectedSingle ? optionMap.get(selectedSingle) ?? null : null;

  const baseValue = multiple
    ? selectedArray.map((id) => optionMap.get(id)).filter((o): o is ComboboxOption => Boolean(o))
    : selectedOption;

  function toggleMulti(opt: ComboboxOption) {
    if (!multiple) return;
    const exists = selectedArray.includes(opt.id);
    const next = exists
      ? selectedArray.filter((id) => id !== opt.id)
      : [...selectedArray, opt.id];
    (onChange as (v: string[]) => void)(next);
  }

  return (
    <div className={[styles.root, className ?? ''].filter(Boolean).join(' ')}>
      <label id={labelId} className={styles.label}>
        {label}
      </label>

      <BaseCombobox.Root
        items={filtered}
        multiple={multiple as never}
        value={baseValue as never}
        open={isOpen}
        inputValue={
          isOpen
            ? query
            : !multiple && selectedOption
              ? selectedOption.label
              : query
        }
        itemToStringLabel={(item: ComboboxOption) => item.label}
        itemToStringValue={(item: ComboboxOption) => item.id}
        isItemEqualToValue={(a: ComboboxOption, b: ComboboxOption) => a.id === b.id}
        filter={() => true}
        onOpenChange={(nextOpen) => {
          setUncontrolledOpen(nextOpen);
          if (!nextOpen) {
            setQuery('');
          }
        }}
        onInputValueChange={(nextQuery, details) => {
          if (details.reason === 'input-change' || details.reason === 'input-clear') {
            setQuery(nextQuery);
          }
        }}
        onItemHighlighted={(item) => {
          highlightedRef.current = (item as ComboboxOption | undefined) ?? null;
        }}
        onValueChange={(nextVal) => {
          if (multiple) {
            const arr = (nextVal as ComboboxOption[]).map((o) => o.id);
            (onChange as (v: string[]) => void)(arr);
          } else {
            const one = nextVal as ComboboxOption | null;
            (onChange as (v: string | null) => void)(one ? one.id : null);
            setQuery('');
          }
        }}
      >
        <div ref={boxRef} className={`${styles.box} ${isOpen ? styles.boxOpen : ''}`}>
          {isOpen && <Icon name="search" size={18} className={styles.icon} />}
          <BaseCombobox.Input
            aria-labelledby={labelId}
            placeholder={placeholder ?? `Search ${label.toLowerCase()}`}
            className={styles.input}
            onKeyDown={(e) => {
              if (multiple && isOpen && e.key === ' ' && query === '' && highlightedRef.current) {
                e.preventDefault();
                toggleMulti(highlightedRef.current);
              }
            }}
          />
          {isOpen && isSearching ? (
            <span className={styles.count}>
              {filtered.length} of {total}
            </span>
          ) : (
            <BaseCombobox.Trigger className={styles.trigger} aria-label={`Toggle ${label}`}>
              <Icon name="chevron-down" size={18} />
            </BaseCombobox.Trigger>
          )}
        </div>

        <BaseCombobox.Portal>
          <BaseCombobox.Positioner anchor={boxRef} sideOffset={8} className={styles.positioner}>
            <BaseCombobox.Popup className={styles.popup}>
              {multiple && (
                <div className={styles.bulkBar}>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => {
                      (onChange as (v: string[]) => void)(filtered.map((o) => o.id));
                    }}
                  >
                    Select all
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => {
                      (onChange as (v: string[]) => void)([]);
                    }}
                  >
                    Clear
                  </Button>
                </div>
              )}

              {filtered.length === 0 && (
                <div className={styles.empty}>{emptyText(query)}</div>
              )}
              <BaseCombobox.List className={styles.list}>
                {hasGroups && grouped
                  ? grouped.map(([groupName, groupOpts]) => (
                      <BaseCombobox.Group key={groupName} className={styles.group}>
                        {groupName && (
                          <BaseCombobox.GroupLabel className={styles.groupLabel}>
                            {groupName}
                          </BaseCombobox.GroupLabel>
                        )}
                        {groupOpts.map((opt) => {
                          const isSelected = multiple
                            ? selectedArray.includes(opt.id)
                            : selectedSingle === opt.id;
                          return (
                            <BaseCombobox.Item key={opt.id} value={opt} className={styles.opt}>
                              {multiple && (
                                <span
                                  className={`${styles.tick} ${isSelected ? styles.tickOn : ''}`}
                                  aria-hidden="true"
                                >
                                  {isSelected && <Icon name="check" size={14} strokeWidth={3} />}
                                </span>
                              )}
                              <span className={styles.optLabel}>{opt.label}</span>
                              {!multiple && isSelected && (
                                <Icon name="check" size={16} strokeWidth={2.4} />
                              )}
                            </BaseCombobox.Item>
                          );
                        })}
                      </BaseCombobox.Group>
                    ))
                  : filtered.map((opt) => {
                      const isSelected = multiple
                        ? selectedArray.includes(opt.id)
                        : selectedSingle === opt.id;
                      return (
                        <BaseCombobox.Item key={opt.id} value={opt} className={styles.opt}>
                          {multiple && (
                            <span
                              className={`${styles.tick} ${isSelected ? styles.tickOn : ''}`}
                              aria-hidden="true"
                            >
                              {isSelected && <Icon name="check" size={14} strokeWidth={3} />}
                            </span>
                          )}
                          <span className={styles.optLabel}>{opt.label}</span>
                          {!multiple && isSelected && (
                            <Icon name="check" size={16} strokeWidth={2.4} />
                          )}
                        </BaseCombobox.Item>
                      );
                    })}
              </BaseCombobox.List>
            </BaseCombobox.Popup>
          </BaseCombobox.Positioner>
        </BaseCombobox.Portal>
      </BaseCombobox.Root>
    </div>
  );
}
