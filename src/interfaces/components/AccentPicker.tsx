import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';
import { Check, MonitorCog } from 'lucide-react';

import { resolveAccent } from '@/config/theme';
import type { Accent } from '@/domain/models';
import { ACCENT_KEYS } from '@/domain/theme';
import { isAccent } from '@/domain/validation';
import { t } from '@/i18n';

interface AccentPickerProps {
  value: Accent;
  /** 系统强调色；`system` 选项用它上色，拿不到时显示默认色。 */
  systemColor: string | null;
  onValueChange: (accent: Accent) => void;
}

/**
 * 强调色色板。
 *
 * 用 RadioGroup 而不是一排 `aria-pressed` 按钮：这本质是「六选一」，
 * 读屏应当读成一组单选而不是六个独立开关，键盘也应当只占一个 Tab 位、
 * 组内用方向键切换——roving tabindex 由 Radix 提供。
 *
 * 最后一格是「跟随系统」：色块用系统强调色填充；拿不到系统色时改用
 * 中性底色加齿轮图标，避免看起来像某个固定色。
 */
export function AccentPicker({ value, systemColor, onValueChange }: AccentPickerProps) {
  return (
    <RadioGroupPrimitive.Root
      aria-label={t('settings.accent.label')}
      value={value}
      onValueChange={(next) => {
        if (isAccent(next)) onValueChange(next);
      }}
      orientation="horizontal"
      loop
      className="flex flex-wrap justify-end gap-2"
    >
      {ACCENT_KEYS.map((accent) => {
        const definition = resolveAccent(accent, systemColor);
        const followsSystem = accent === 'system' && !systemColor;
        return (
          <RadioGroupPrimitive.Item
            key={accent}
            value={accent}
            aria-label={t(definition.labelKey)}
            className="swatch focus-ring"
            style={{
              backgroundColor: followsSystem ? 'var(--surface-3)' : definition.value,
              color: definition.foreground,
            }}
          >
            {/* 拿不到系统色时用齿轮图标占位；两者叠在同一个网格格里，
                选中后对勾盖在齿轮上，而不是把色块撑成两行。 */}
            {followsSystem ? (
              <MonitorCog
                className="col-start-1 row-start-1 h-4 w-4 opacity-70"
                aria-hidden="true"
              />
            ) : null}
            <RadioGroupPrimitive.Indicator className="col-start-1 row-start-1">
              <Check className="h-4 w-4" aria-hidden="true" />
            </RadioGroupPrimitive.Indicator>
          </RadioGroupPrimitive.Item>
        );
      })}
    </RadioGroupPrimitive.Root>
  );
}
