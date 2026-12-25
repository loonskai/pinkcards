import { Menu as BaseMenu } from '@base-ui/react/menu';
import type { ReactElement } from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import { Tag } from '../Tag/Tag';
import styles from './Menu.module.css';

export type MenuItemDef = {
  id?: string;
  label: string;
  icon?: IconName;
  shortcut?: string;
  danger?: boolean;
  onSelect: () => void;
};

export type MenuProps = {
  trigger: ReactElement;
  items: readonly MenuItemDef[];
  /** Selected item id; makes this a one-choice radio menu. */
  choice?: string;
  align?: 'start' | 'end';
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  label?: string;
  className?: string;
};

export function Menu({
  trigger,
  items,
  choice,
  align = 'start',
  open,
  onOpenChange,
  label,
  className,
}: MenuProps) {
  const isOneChoice = choice !== undefined;

  if (import.meta.env.DEV) {
    if (items.length > 8) {
      console.warn('Menu expects at most 8 items.');
    }
    if (isOneChoice && items.some((i) => i.danger)) {
      console.warn('Menu: danger items are not allowed in a one-choice menu.');
    }
  }

  return (
    <BaseMenu.Root open={open} onOpenChange={onOpenChange}>
      <BaseMenu.Trigger render={trigger} />
      <BaseMenu.Portal>
        <BaseMenu.Positioner align={align} sideOffset={8} className={styles.positioner}>
          <BaseMenu.Popup
            aria-label={label}
            className={[styles.list, className ?? ''].filter(Boolean).join(' ')}
          >
            {isOneChoice ? (
              <BaseMenu.RadioGroup value={choice}>
                {items.map((item) => {
                  const id = item.id ?? item.label;
                  const checked = id === choice;
                  return (
                    <BaseMenu.RadioItem
                      key={id}
                      value={id}
                      className={styles.opt}
                      onClick={() => item.onSelect()}
                    >
                      {item.icon && <Icon name={item.icon} size={18} />}
                      <span className={styles.grow}>{item.label}</span>
                      {checked && <Icon name="check" size={16} strokeWidth={2.4} />}
                    </BaseMenu.RadioItem>
                  );
                })}
              </BaseMenu.RadioGroup>
            ) : (
              items.map((item) => {
                const id = item.id ?? item.label;
                return (
                  <BaseMenu.Item
                    key={id}
                    className={`${styles.opt} ${item.danger ? styles.danger : ''}`}
                    onClick={() => item.onSelect()}
                  >
                    {item.icon && <Icon name={item.icon} size={18} />}
                    <span className={styles.grow}>{item.label}</span>
                    {item.shortcut && <Tag kind="key">{item.shortcut}</Tag>}
                  </BaseMenu.Item>
                );
              })
            )}
          </BaseMenu.Popup>
        </BaseMenu.Positioner>
      </BaseMenu.Portal>
    </BaseMenu.Root>
  );
}
