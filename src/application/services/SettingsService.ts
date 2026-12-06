import { DEFAULT_DEVICE_SETTINGS } from '@/domain/defaults';
import type { AppStatus, DeviceSettings } from '@/domain/models';
import { normalizeDeviceSettings } from '@/domain/validation';

import type { SettingsPort } from '../ports';

export interface SaveResult {
  settings: DeviceSettings;
  status: AppStatus;
}

export class SettingsService {
  constructor(private readonly settings: SettingsPort) {}

  async save(settings: DeviceSettings): Promise<SaveResult> {
    const status = await this.settings.configure(normalizeDeviceSettings(settings));
    return { settings: status.settings, status };
  }

  reset(): Promise<SaveResult> {
    return this.save(DEFAULT_DEVICE_SETTINGS);
  }
}
