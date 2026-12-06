import { Switch } from '../Switch';

interface LabeledSwitchProps {
  label: string;
  hint: string;
  checked: boolean;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}

/** 左侧标签与说明、右侧开关的一行。 */
export function LabeledSwitch({ label, hint, checked, disabled, onChange }: LabeledSwitchProps) {
  return (
    <div className="flex items-start justify-between gap-3">
      <div className="min-w-0">
        <p className="text-xs font-medium text-muted">{label}</p>
        <p className="mt-0.5 text-xs leading-relaxed text-muted">{hint}</p>
      </div>
      <Switch checked={checked} disabled={disabled} ariaLabel={label} onCheckedChange={onChange} />
    </div>
  );
}
