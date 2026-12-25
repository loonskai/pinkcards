type SwitchProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
};

export function Switch({ checked, onChange, label, disabled }: SwitchProps) {
  return (
    <label className="soft-switch">
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="soft-switch-track" aria-hidden="true">
        <span className="soft-switch-thumb" />
      </span>
      <span className="soft-switch-text">{label}</span>
    </label>
  );
}
