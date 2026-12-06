import type { PlayerCapability } from '@/domain/models';
import type { TranslationKey } from '@/i18n';

/**
 * 能力到文案的单一映射。
 *
 * 插件表单的能力选择器（`CapabilityPicker`）与投屏选择窗的适配器说明都需要
 * 同一套叫法，集中在这里避免两处各自维护一份。
 */
export const CAPABILITY_LABEL_KEYS: Record<PlayerCapability, TranslationKey> = {
  pause: 'castPicker.capabilities.pause',
  seek: 'castPicker.capabilities.seek',
  volume: 'castPicker.capabilities.volume',
  mute: 'castPicker.capabilities.mute',
  speed: 'castPicker.capabilities.speed',
  snapshot: 'castPicker.capabilities.snapshot',
};
