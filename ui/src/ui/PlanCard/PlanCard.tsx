import { Button } from '../Button/Button';
import { Icon } from '../Icon/Icon';
import { Tag } from '../Tag/Tag';
import styles from './PlanCard.module.css';

export type PlanId = 'free' | 'plus';

export type PlanPrice = {
  amount: string;
  currency: string;
  period?: string;
  taxNote?: string;
};

export type PlanCardProps = {
  plan: PlanId;
  price: PlanPrice;
  /** Up to 5 feature bullets. */
  features: readonly string[];
  current?: boolean;
  onChoose: (plan: PlanId) => void;
  className?: string;
};

export function PlanCard({
  plan,
  price,
  features,
  current = false,
  onChoose,
  className,
}: PlanCardProps) {
  if (import.meta.env.DEV && features.length > 5) {
    console.warn(`PlanCard: expected at most 5 features, got ${features.length}.`);
  }

  const name = plan === 'free' ? 'Free' : 'Plus';
  const highlighted = !current && plan === 'plus';
  const priceText = `${price.currency}${price.amount}${price.period ? ` ${price.period}` : ''}`;
  const buttonLabel = current ? `Stay on ${name}` : plan === 'plus' ? 'Get Plus' : 'Switch to Free';

  return (
    <section
      aria-label={`${name} plan`}
      className={[
        styles.card,
        highlighted ? styles.highlighted : '',
        className ?? '',
      ]
        .filter(Boolean)
        .join(' ')}
    >
      <div className={styles.header}>
        <h3 className={styles.name}>{name}</h3>
        {current && <Tag>Your plan</Tag>}
      </div>

      <div className={styles.priceBlock}>
        <span className={styles.price}>{priceText}</span>
        {price.taxNote && <span className={styles.tax}>{price.taxNote}</span>}
      </div>

      <ul className={styles.features}>
        {features.slice(0, 5).map((feat) => (
          <li key={feat} className={styles.feature}>
            <Icon name="check" size={16} strokeWidth={2.4} className={styles.check} />
            <span>{feat}</span>
          </li>
        ))}
      </ul>

      <div className={styles.cta}>
        <Button
          variant={current ? 'secondary' : 'primary'}
          block
          onClick={() => onChoose(plan)}
        >
          {buttonLabel}
        </Button>
      </div>
    </section>
  );
}
