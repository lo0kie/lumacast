import { useCallback, useEffect, useRef, useState } from 'react';
import { useLatest, useMountedState, useTimeoutFn, useUnmount } from 'react-use';

import type { DeviceSettings } from '@/domain/models';
import { normalizeDeviceSettings } from '@/domain/validation';
import { createLogger } from '@/shared/logger';

const log = createLogger('settings');

/** 输入停下来多久才落盘；太短会让每次按键都写一次配置。 */
export const AUTO_SAVE_DELAY_MS = 400;

function sameDeviceSettings(left: DeviceSettings, right: DeviceSettings): boolean {
  return (
    left.friendlyName === right.friendlyName &&
    left.httpPort === right.httpPort &&
    left.autoStart === right.autoStart &&
    left.startMinimized === right.startMinimized &&
    left.closeToTray === right.closeToTray &&
    left.showShortcut === right.showShortcut
  );
}

interface UseAutoSaveSettingsOptions {
  /** 后端实际生效的值；外部改动会同步回草稿。 */
  settings: DeviceSettings;
  save: (next: DeviceSettings) => Promise<boolean>;
  /**
   * 草稿被本 hook 替换时通知调用方（保存成功后的归一化值、失败后的回退值）。
   * 页面用它同步那些不适合放进 `DeviceSettings` 的输入文本，例如端口。
   */
  onDraftSynced?: (next: DeviceSettings) => void;
}

/**
 * 设备设置的自动保存。
 *
 * 草稿在本地累积，用户停手 400ms 后提交；提交串行排队，保证后写覆盖先写。
 * 保存失败时回退到后端实际生效的值——否则界面会继续展示未注册的快捷键。
 * 卸载时若有未保存的草稿，补一次「尽力而为」的保存。
 */
export function useAutoSaveSettings({ settings, save, onDraftSynced }: UseAutoSaveSettingsOptions) {
  const [draft, setDraft] = useState<DeviceSettings>(settings);
  const [revision, setRevision] = useState(0);
  const dirty = useRef(false);
  const latestDraft = useRef(settings);
  const latestDraftRef = useLatest(draft);
  const revisionRef = useRef(0);
  const saveRef = useLatest(save);
  const savedSettingsRef = useLatest(settings);
  const syncedRef = useLatest(onDraftSynced);
  const saveQueue = useRef<Promise<void>>(Promise.resolve());
  const isMounted = useMountedState();

  /** 用一份新值替换草稿，并通知调用方同步伴生状态。 */
  const replaceDraft = useCallback(
    (next: DeviceSettings): void => {
      latestDraft.current = next;
      setDraft(next);
      syncedRef.current?.(next);
    },
    [syncedRef],
  );

  // 外部值变化时跟随，但不要覆盖用户正在编辑的草稿。
  useEffect(() => {
    if (dirty.current) return;
    if (sameDeviceSettings(latestDraftRef.current, settings)) return;
    replaceDraft(settings);
  }, [latestDraftRef, replaceDraft, settings]);

  // 自动保存：revision 变化后延迟提交，始终以最新草稿为准并串行落盘。
  const [, stopAutoSave, startAutoSave] = useTimeoutFn(() => {
    if (!dirty.current) return;
    const currentRevision = revisionRef.current;
    const snapshot = latestDraft.current;
    saveQueue.current = saveQueue.current
      .then(async () => {
        // 重置/放弃草稿会让 revision 前进；此时旧快照不能再写回后端。
        if (revisionRef.current !== currentRevision) return;
        const ok = await saveRef.current(snapshot);
        if (!isMounted() || revisionRef.current !== currentRevision) return;
        if (!ok) {
          // 保存失败时回到后端实际生效的值，避免界面继续展示未注册的快捷键。
          dirty.current = false;
          replaceDraft(savedSettingsRef.current);
          return;
        }
        dirty.current = false;
        replaceDraft(normalizeDeviceSettings(snapshot));
      })
      .catch((cause: unknown) => {
        log.error('settings auto-save failed', { error: String(cause) });
      });
  }, AUTO_SAVE_DELAY_MS);

  // 定时器只随 revision 重启：没有分叉时保持停止。
  useEffect(() => {
    if (!dirty.current) {
      stopAutoSave();
      return undefined;
    }
    startAutoSave();
    return () => {
      stopAutoSave();
    };
  }, [revision, startAutoSave, stopAutoSave]);

  useUnmount(() => {
    if (!dirty.current) return;
    saveQueue.current = saveQueue.current
      .then(async () => {
        await saveRef.current(latestDraft.current);
      })
      .catch((cause: unknown) => {
        log.error('settings cleanup save failed', { error: String(cause) });
      });
  });

  /** 写入草稿并安排一次提交。 */
  const applyDraft = useCallback((next: DeviceSettings): void => {
    latestDraft.current = next;
    setDraft(next);
    dirty.current = true;
    revisionRef.current += 1;
    setRevision(revisionRef.current);
  }, []);

  const patch = useCallback(
    (partial: Partial<DeviceSettings>): void => {
      applyDraft({ ...latestDraft.current, ...partial });
    },
    [applyDraft],
  );

  /**
   * 重置流程用：把草稿换成默认值并取消待提交的内容。
   * 排队的保存仍会跑完，但结果因为 revision 变了而被丢弃。
   */
  const adopt = useCallback(
    (next: DeviceSettings): void => {
      dirty.current = false;
      revisionRef.current += 1;
      setRevision(revisionRef.current);
      replaceDraft(next);
    },
    [replaceDraft],
  );

  /**
   * 串行执行一次写操作，保证它排在所有自动保存之后；失败只记日志，
   * 队列不会因单次失败而中断。
   */
  const runSerial = useCallback(
    (failureMessage: string, task: () => Promise<void>): Promise<void> => {
      const next = saveQueue.current.then(task).catch((cause: unknown) => {
        log.error(failureMessage, { error: String(cause) });
      });
      saveQueue.current = next;
      return next;
    },
    [],
  );

  return { draft, revision, isMounted, applyDraft, patch, adopt, runSerial };
}
