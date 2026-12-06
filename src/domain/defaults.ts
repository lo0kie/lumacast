import { SHARED_CONFIG } from '@/contracts';
import { DEVICE } from './constants';
import { DEFAULT_LOCALE } from './locale';
import type { DeviceSettings, DeviceStatus, MediaSession, Preferences } from './models';
import { DEFAULT_THEME } from './theme';

export const DEFAULT_DEVICE_SETTINGS: DeviceSettings = {
  friendlyName: DEVICE.defaultFriendlyName,
  httpPort: DEVICE.defaultHttpPort,
  autoStart: false,
  startMinimized: false,
  closeToTray: true,
  showShortcut: DEVICE.defaultShowShortcut,
};

export const DEFAULT_PREFERENCES: Preferences = {
  theme: DEFAULT_THEME,
  language: DEFAULT_LOCALE,
};

export function createEmptySession(): MediaSession {
  return {
    uri: null,
    title: null,
    durationSecs: null,
    positionSecs: 0,
    state: 'no_media',
    speed: 1,
    updatedAt: new Date().toISOString(),
    target: null,
  };
}

export function createDefaultStatus(): DeviceStatus {
  return {
    running: false,
    friendlyName: DEFAULT_DEVICE_SETTINGS.friendlyName,
    udn: '',
    address: null,
    port: DEFAULT_DEVICE_SETTINGS.httpPort,
    interfaces: [],
    session: createEmptySession(),
    volume: SHARED_CONFIG.volume.default,
    muted: false,
  };
}
