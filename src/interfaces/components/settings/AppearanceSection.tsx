import { DENSITIES } from '@/config/theme';
import {
  LANGUAGE_PREFERENCES,
  isLanguagePreference,
  type LanguagePreference,
} from '@/domain/locale';
import type { ThemeMode, ThemeSettings } from '@/domain/models';
import { DEFAULT_THEME, DENSITY_KEYS, THEME_MODES, THEME_RANGES } from '@/domain/theme';
import { t, type TranslationKey } from '@/i18n';
import { AccentPicker } from '@/interfaces/components/AccentPicker';
import { SectionHeading } from '@/interfaces/components/SectionHeading';
import { SegmentedControl } from '@/interfaces/components/SegmentedControl';
import { Select } from '@/interfaces/components/Select';
import { Slider } from '@/interfaces/components/Slider';

import { SettingRow } from './SettingRow';

const MODE_LABEL_KEYS: Record<ThemeMode, TranslationKey> = {
  system: 'settings.appearance.modeSystem',
  light: 'settings.appearance.modeLight',
  dark: 'settings.appearance.modeDark',
};

const LANGUAGE_LABEL_KEYS: Record<LanguagePreference, TranslationKey> = {
  system: 'settings.language.system',
  'zh-CN': 'settings.language.zhCN',
};

export interface FontOption {
  value: string;
  label: string;
}

interface AppearanceSectionProps {
  theme: ThemeSettings;
  language: LanguagePreference;
  /** 系统强调色；尚未取到时为 null。 */
  systemAccent: string | null;
  fontOptions: readonly FontOption[];
  fontsLoading: boolean;
  onPatchTheme: (partial: Partial<ThemeSettings>) => void;
  onLanguageChange: (next: LanguagePreference) => void;
}

/** 外观：模式、密度、强调色、字体与缩放。 */
export function AppearanceSection({
  theme,
  language,
  systemAccent,
  fontOptions,
  fontsLoading,
  onPatchTheme,
  onLanguageChange,
}: AppearanceSectionProps) {
  return (
    <section className="panel-group" aria-labelledby="settings-appearance-title">
      <SectionHeading id="settings-appearance-title" title={t('settings.appearance.title')} />

      <div className="panel">
        <div className="panel-body">
          <SettingRow label={t('settings.appearance.mode')} inline>
            <SegmentedControl
              value={theme.mode}
              onValueChange={(mode) => {
                onPatchTheme({ mode });
              }}
              options={THEME_MODES.map((mode) => ({
                value: mode,
                label: t(MODE_LABEL_KEYS[mode]),
              }))}
              ariaLabel={t('settings.appearance.mode')}
            />
          </SettingRow>

          <SettingRow label={t('settings.density.label')} inline>
            <SegmentedControl
              value={theme.density}
              onValueChange={(density) => {
                onPatchTheme({ density });
              }}
              options={DENSITY_KEYS.map((density) => ({
                value: density,
                label: t(DENSITIES[density].labelKey),
              }))}
              ariaLabel={t('settings.density.label')}
            />
          </SettingRow>

          <SettingRow label={t('settings.accent.label')} inline>
            <AccentPicker
              value={theme.accent}
              systemColor={systemAccent}
              onValueChange={(accent) => {
                onPatchTheme({ accent });
              }}
            />
          </SettingRow>

          <SettingRow label={t('settings.appearance.fontFamily')} htmlFor="font-family" inline>
            <Select
              id="font-family"
              value={theme.fontFamily}
              disabled={fontsLoading}
              onValueChange={(value) => {
                onPatchTheme({ fontFamily: value });
              }}
              options={fontOptions}
            />
          </SettingRow>

          <SettingRow label={t('settings.appearance.fontScale')} inline slider>
            {/* 滑块是 w-full，在 inline 行的 auto 列里会塌成 0，需给容器固定宽度。 */}
            <div className="scale-control flex items-center gap-3">
              <Slider
                value={theme.fontScale}
                min={THEME_RANGES.fontScale.min}
                max={THEME_RANGES.fontScale.max}
                step={THEME_RANGES.fontScale.step}
                mark={DEFAULT_THEME.fontScale}
                onValueChange={(fontScale) => {
                  onPatchTheme({ fontScale });
                }}
                ariaLabel={t('settings.appearance.fontScale')}
                ariaValueText={`${String(Math.round(theme.fontScale * 100))}%`}
                className="flex-1"
              />
              <span className="scale-readout">{Math.round(theme.fontScale * 100)}%</span>
            </div>
          </SettingRow>

          <SettingRow label={t('settings.appearance.appScale')} inline slider>
            <div className="scale-control flex items-center gap-3">
              <Slider
                value={theme.appScale}
                min={THEME_RANGES.appScale.min}
                max={THEME_RANGES.appScale.max}
                step={THEME_RANGES.appScale.step}
                mark={DEFAULT_THEME.appScale}
                onValueChange={(appScale) => {
                  onPatchTheme({ appScale });
                }}
                ariaLabel={t('settings.appearance.appScale')}
                ariaValueText={`${String(Math.round(theme.appScale * 100))}%`}
                className="flex-1"
              />
              <span className="scale-readout">{Math.round(theme.appScale * 100)}%</span>
            </div>
          </SettingRow>

          <SettingRow label={t('settings.language.label')} htmlFor="interface-language" inline>
            <Select
              id="interface-language"
              value={language}
              onValueChange={(value) => {
                if (!isLanguagePreference(value)) return;
                onLanguageChange(value);
              }}
              options={LANGUAGE_PREFERENCES.map((item) => ({
                value: item,
                label: t(LANGUAGE_LABEL_KEYS[item]),
              }))}
            />
          </SettingRow>
        </div>
      </div>
    </section>
  );
}
