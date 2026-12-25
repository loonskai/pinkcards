import { Fragment } from 'react';
import { Icon } from '../Icon/Icon';
import { Menu } from '../Menu/Menu';
import styles from './Breadcrumb.module.css';

export type BreadcrumbItem = {
  label: string;
  href: string;
};

export type BreadcrumbProps = {
  /** At least two items; the current page is last. */
  items: readonly [BreadcrumbItem, BreadcrumbItem, ...BreadcrumbItem[]];
  /** Turns the last item into a menu to switch to a neighbour. */
  siblings?: readonly BreadcrumbItem[];
  onNavigate?: (href: string, item: BreadcrumbItem) => void;
  className?: string;
};

export function Breadcrumb({ items, siblings, onNavigate, className }: BreadcrumbProps) {
  const parents = items.slice(0, -1);
  const current = items[items.length - 1];

  return (
    <nav
      aria-label="You are here"
      className={[styles.nav, className ?? ''].filter(Boolean).join(' ')}
    >
      <ol className={styles.list}>
        {parents.map((item, idx) => (
          <Fragment key={item.href + item.label}>
            <li className={`${styles.li} ${idx > 0 ? styles.middle : ''}`}>
              <a
                href={item.href}
                className={styles.link}
                onClick={(e) => {
                  if (onNavigate) {
                    e.preventDefault();
                    onNavigate(item.href, item);
                  }
                }}
              >
                {item.label}
              </a>
            </li>
            <li aria-hidden="true" className={styles.sep}>
              ›
            </li>
          </Fragment>
        ))}

        <li className={styles.li}>
          {siblings && siblings.length > 0 ? (
            <Menu
              label={`Switch ${current.label}`}
              choice={current.href}
              trigger={
                <button type="button" className={styles.chip} aria-current="page">
                  <span>{current.label}</span>
                  <Icon name="chevron-down" size={14} />
                </button>
              }
              items={siblings.map((sib) => ({
                id: sib.href,
                label: sib.label,
                onSelect: () => {
                  if (onNavigate) {
                    onNavigate(sib.href, sib);
                  }
                },
              }))}
            />
          ) : (
            <span aria-current="page" className={styles.current}>
              {current.label}
            </span>
          )}
        </li>
      </ol>
    </nav>
  );
}
