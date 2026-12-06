import { DEVICE } from '@/domain/constants';
import { DEFAULT_DEVICE_SETTINGS } from '@/domain/defaults';
import type { DeviceSettings } from '@/domain/models';
import { t } from '@/i18n';
import { SectionHeading } from '@/interfaces/components/SectionHeading';
import { ShortcutInput } from '@/interfaces/components/ShortcutInput';
import { Switch } from '@/interfaces/components/Switch';
import { TextInput } from '@/interfaces/components/TextInput';

import { SettingRow } from './SettingRow';

interface DeviceSectionProps {
  draft: DeviceSettings;
  /** 端口保留用户输入的原始文本，空串时不写成 0。 */
  portText: string;
  onPortTextChange: (next: string) => void;
  onPatch: (partial: Partial<DeviceSettings>) => void;
  onSuspendShortcut: () => Promise<void>;
  onResumeShortcut: () => Promise<void>;
}

/** 设备：名称、HTTP 端口、启动行为与全局快捷键。 */
export function DeviceSection({
  draft,
  portText,
  onPortTextChange,
  onPatch,
  onSuspendShortcut,
  onResumeShortcut,
}: DeviceSectionProps) {
  return (
    <section className="panel-group" aria-labelledby="settings-device-title">
      <SectionHeading id="settings-device-title" title={t('settings.device.title')} />

      <div className="panel">
        <div className="panel-body">
          <SettingRow label={t('settings.device.friendlyName')} htmlFor="friendly-name">
            <TextInput
              id="friendly-name"
              value={draft.friendlyName}
              maxLength={DEVICE.maxFriendlyNameLength}
              onChange={(event) => {
                onPatch({ friendlyName: event.target.value });
              }}
            />
          </SettingRow>

          <SettingRow label={t('settings.device.port')} htmlFor="http-port">
            <TextInput
              id="http-port"
              type="number"
              min={DEVICE.minPort}
              max={DEVICE.maxPort}
              value={portText}
              onChange={(event) => {
                // 保留用户输入的原始文本，空串时不要偷偷变成 0。
                const next = event.target.value;
                onPortTextChange(next);
                if (next !== '') onPatch({ httpPort: Number(next) });
              }}
              onClear={() => {
                // 清空后回落为默认端口，避免留下无效值。
                onPortTextChange(String(DEFAULT_DEVICE_SETTINGS.httpPort));
                onPatch({ httpPort: DEFAULT_DEVICE_SETTINGS.httpPort });
              }}
            />
          </SettingRow>

          <SettingRow label={t('settings.device.autoStart')} htmlFor="auto-start" inline>
            <Switch
              id="auto-start"
              checked={draft.autoStart}
              onCheckedChange={(checked) => {
                onPatch({ autoStart: checked });
              }}
            />
          </SettingRow>

          <SettingRow label={t('settings.device.startMinimized')} htmlFor="start-minimized" inline>
            <Switch
              id="start-minimized"
              checked={draft.startMinimized}
              onCheckedChange={(checked) => {
                onPatch({ startMinimized: checked });
              }}
            />
          </SettingRow>

          <SettingRow label={t('settings.device.closeToTray')} htmlFor="close-to-tray" inline>
            <Switch
              id="close-to-tray"
              checked={draft.closeToTray}
              onCheckedChange={(checked) => {
                onPatch({ closeToTray: checked });
              }}
            />
          </SettingRow>

          <SettingRow label={t('settings.device.showShortcut')} htmlFor="show-shortcut">
            <ShortcutInput
              id="show-shortcut"
              value={draft.showShortcut}
              onCommit={(shortcut) => {
                onPatch({ showShortcut: shortcut });
              }}
              onSuspend={onSuspendShortcut}
              onResume={onResumeShortcut}
            />
          </SettingRow>
        </div>
      </div>
    </section>
  );
}
