import { RotateCcw } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { useAsync, useAsyncFn } from 'react-use';
import { useShallow } from 'zustand/react/shallow';

import { useAppStore } from '@/application/store';
import { DEFAULT_DEVICE_SETTINGS, DEFAULT_PREFERENCES } from '@/domain/defaults';
import type { DeviceSettings, ThemeSettings } from '@/domain/models';
import { normalizeDeviceSettings } from '@/domain/validation';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { ConfirmActionDialog } from '@/interfaces/components/ConfirmActionDialog';
import { PageHeader } from '@/interfaces/components/PageHeader';
import {
  AppearanceSection,
  type FontOption,
} from '@/interfaces/components/settings/AppearanceSection';
import { DeviceSection } from '@/interfaces/components/settings/DeviceSection';
import { MaintenanceSection } from '@/interfaces/components/settings/MaintenanceSection';
import { useAutoSaveSettings } from '@/interfaces/hooks/useAutoSaveSettings';
import { useBoolean } from 'react-use';
import { useToast } from '@/interfaces/hooks/useToast';
import { useWarnOnError } from '@/interfaces/hooks/useWarnOnError';
import { applyTheme } from '@/interfaces/providers/themeRuntime';
import { createLogger } from '@/shared/logger';

const log = createLogger('settings');
const EMPTY_FONTS: string[] = [];

/** Human-readable byte count for the maintenance row. */
function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function SettingsPage() {
  const { settings, preferences, systemAccent } = useAppStore(
    useShallow((state) => ({
      settings: state.settings,
      preferences: state.preferences,
      systemAccent: state.systemAccent,
    })),
  );
  const {
    saveSettings,
    resetSettings,
    savePreferences,
    listSystemFonts,
    beginShortcutCapture,
    resumeShortcut,
    getCacheInfo,
    clearCache,
    exportLogs,
  } = useAppStore(
    useShallow((state) => ({
      saveSettings: state.saveSettings,
      resetSettings: state.resetSettings,
      savePreferences: state.savePreferences,
      listSystemFonts: state.listSystemFonts,
      beginShortcutCapture: state.beginShortcutCapture,
      resumeShortcut: state.resumeShortcut,
      getCacheInfo: state.getCacheInfo,
      clearCache: state.clearCache,
      exportLogs: state.exportLogs,
    })),
  );
  const toast = useToast();
  // 端口用字符串草稿，避免空输入被 Number('') 变成 0。
  const [portText, setPortText] = useState(() => String(settings.httpPort));
  const [resetting, setResetting] = useBoolean(false);
  const [resetDialogOpen, setResetDialogOpen] = useBoolean(false);
  const [clearingCache, setClearingCache] = useBoolean(false);
  const [clearCacheDialogOpen, setClearCacheDialogOpen] = useBoolean(false);
  const [exportingLogs, setExportingLogs] = useBoolean(false);

  const fontsState = useAsync(listSystemFonts, [listSystemFonts]);
  const fontsLoading = fontsState.loading;
  const systemFonts = fontsState.value ?? EMPTY_FONTS;
  // 缓存信息在设置页按需读取；清理成功后重新执行请求刷新。
  const [cacheInfoState, refreshCacheInfo] = useAsyncFn(getCacheInfo, [getCacheInfo]);

  useEffect(() => {
    void refreshCacheInfo();
  }, [refreshCacheInfo]);

  const cacheDescription = cacheInfoState.loading
    ? t('settings.maintenance.calculating')
    : cacheInfoState.value
      ? t('settings.maintenance.cacheSize', {
          size: formatBytes(cacheInfoState.value.logBytes),
          count: t('settings.maintenance.logFiles', { count: cacheInfoState.value.logFiles }),
        })
      : t('settings.maintenance.description');

  useWarnOnError(fontsState.error, 'system font list failed', log);
  useWarnOnError(cacheInfoState.error, 'cache info failed', log);

  const autoSave = useAutoSaveSettings({
    settings,
    save: saveSettings,
    onDraftSynced: (next) => {
      setPortText(String(next.httpPort));
    },
  });

  const patchTheme = useCallback(
    (partial: Partial<ThemeSettings>): void => {
      const theme = { ...preferences.theme, ...partial };
      applyTheme(theme, systemAccent);
      savePreferences({ ...preferences, theme });
    },
    [preferences, savePreferences, systemAccent],
  );

  const resetAllSettings = async (): Promise<void> => {
    setResetting(true);
    await autoSave.runSerial('settings reset failed', async () => {
      const ok = await resetSettings();
      if (!autoSave.isMounted()) return;
      if (!ok) {
        // 重置失败时保留草稿，让用户可以直接重试或继续编辑。
        setResetDialogOpen(false);
        return;
      }
      savePreferences(DEFAULT_PREFERENCES);
      autoSave.adopt(normalizeDeviceSettings(DEFAULT_DEVICE_SETTINGS));
      toast.show(t('settings.resetToast'));
    });
    if (!autoSave.isMounted()) return;
    setResetting(false);
    setResetDialogOpen(false);
  };

  const handleClearCache = async (): Promise<void> => {
    setClearingCache(true);
    try {
      await clearCache();
      toast.show(t('settings.maintenance.clearToast'));
      void refreshCacheInfo();
    } catch (cause) {
      log.warn('cache clear failed', { error: String(cause) });
      if (autoSave.isMounted()) toast.show(t('settings.maintenance.errorToast'));
    } finally {
      if (autoSave.isMounted()) {
        setClearingCache(false);
        setClearCacheDialogOpen(false);
      }
    }
  };

  const handleExportLogs = async (): Promise<void> => {
    setExportingLogs(true);
    try {
      const saved = await exportLogs();
      if (saved && autoSave.isMounted()) toast.show(t('settings.maintenance.exportToast'));
    } catch (cause) {
      log.warn('log export failed', { error: String(cause) });
      if (autoSave.isMounted()) toast.show(t('settings.maintenance.errorToast'));
    } finally {
      if (autoSave.isMounted()) setExportingLogs(false);
    }
  };

  const fontOptions = useMemo<FontOption[]>(() => {
    const names = new Set(systemFonts);
    const current = preferences.theme.fontFamily;
    if (current !== 'system') names.add(current);
    const sorted = [...names].sort((left, right) =>
      left.localeCompare(right, 'zh-Hans', { sensitivity: 'base' }),
    );
    return [
      { value: 'system', label: t('settings.font.system') },
      ...sorted.map((name) => ({ value: name, label: name })),
    ];
  }, [preferences.theme.fontFamily, systemFonts]);

  const draft: DeviceSettings = autoSave.draft;

  return (
    <div className="page-body">
      <PageHeader
        title={t('settings.title')}
        actions={
          <Button
            variant="danger"
            size="sm"
            loading={resetting}
            icon={<RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />}
            onClick={() => {
              setResetDialogOpen(true);
            }}
          >
            {t('settings.resetAll')}
          </Button>
        }
      />

      <ConfirmActionDialog
        open={resetDialogOpen}
        title={t('settings.resetTitle')}
        description={t('settings.resetConfirm')}
        confirmLabel={t('settings.resetConfirmAction')}
        tone="danger"
        pending={resetting}
        onDismiss={() => {
          setResetDialogOpen(false);
        }}
        onConfirm={resetAllSettings}
      />

      <ConfirmActionDialog
        open={clearCacheDialogOpen}
        title={t('settings.maintenance.clearTitle')}
        description={t('settings.maintenance.clearConfirm')}
        confirmLabel={t('settings.maintenance.clearConfirmAction')}
        tone="danger"
        pending={clearingCache}
        onDismiss={() => {
          setClearCacheDialogOpen(false);
        }}
        onConfirm={handleClearCache}
      />

      <DeviceSection
        draft={draft}
        portText={portText}
        onPortTextChange={setPortText}
        onPatch={autoSave.patch}
        onSuspendShortcut={beginShortcutCapture}
        onResumeShortcut={resumeShortcut}
      />

      <AppearanceSection
        theme={preferences.theme}
        language={preferences.language}
        systemAccent={systemAccent}
        fontOptions={fontOptions}
        fontsLoading={fontsLoading}
        onPatchTheme={patchTheme}
        onLanguageChange={(language) => {
          savePreferences({ ...preferences, language });
        }}
      />

      <MaintenanceSection
        cacheDescription={cacheDescription}
        exportingLogs={exportingLogs}
        clearingCache={clearingCache}
        onExportLogs={() => void handleExportLogs()}
        onOpenClearCache={() => {
          setClearCacheDialogOpen(true);
        }}
      />
    </div>
  );
}
