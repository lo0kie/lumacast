import { useCallback, useState } from 'react';

import type { PluginInfo, PluginRunInfo } from '@/domain/models';
import { t } from '@/i18n';
import type { PluginImportKind } from '@/interfaces/components/PluginImportDialog';
import { useToast } from '@/interfaces/hooks/useToast';

interface UsePluginDialogsOptions {
  setEnabled: (id: string, enabled: boolean) => Promise<boolean>;
  setBuiltinPlayerEnabled: (id: string, enabled: boolean) => Promise<boolean>;
  trust: (id: string) => Promise<boolean>;
  untrust: (id: string) => Promise<boolean>;
  remove: (id: string) => Promise<boolean>;
  test: (id: string) => Promise<PluginRunInfo | null>;
  importPlugins: (source: string) => Promise<PluginInfo[] | null>;
  pickImportFolder: () => Promise<string | null>;
  pickImportArchive: () => Promise<string | null>;
}

/**
 * 插件页上所有「一次性动作」的状态：开关、删除、信任、撤销、导入、测试与编辑器。
 *
 * 每个动作都是「设 pending → 调用 → 清 pending」，放在一起后页面本体只剩布局，
 * 串行约束（落盘期间禁用其它写操作）也集中在一处。
 */
export function usePluginDialogs({
  setEnabled,
  setBuiltinPlayerEnabled,
  trust,
  untrust,
  remove,
  test,
  importPlugins,
  pickImportFolder,
  pickImportArchive,
}: UsePluginDialogsOptions) {
  const toast = useToast();
  // 全局串行：任何开关在落盘期间都禁用，避免旧快照覆盖新状态。
  const [pending, setPending] = useState<string | null>(null);
  const [pendingBuiltin, setPendingBuiltin] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<PluginInfo | null>(null);
  const [deletePending, setDeletePending] = useState(false);
  // 首次启用未信任插件是安全决定：先确认，再让它的代码跑起来。
  const [trusting, setTrusting] = useState<PluginInfo | null>(null);
  const [trustPending, setTrustPending] = useState(false);
  const [revoking, setRevoking] = useState<PluginInfo | null>(null);
  const [untrustPending, setUntrustPending] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [importBusy, setImportBusy] = useState<PluginImportKind | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const [testing, setTesting] = useState<string | null>(null);
  // 目标在关闭后保留（只翻转 `editorOpen`），编辑器才能播完关闭动画。
  const [editorTarget, setEditorTarget] = useState<string | null>(null);
  const [editorFile, setEditorFile] = useState<string | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorSession, setEditorSession] = useState(0);

  /** `initialFile` 决定编辑器先打开哪个文件。 */
  const openEditor = useCallback((id: string, initialFile?: string): void => {
    setEditorTarget(id);
    setEditorFile(initialFile ?? null);
    setEditorSession((session) => session + 1);
    setEditorOpen(true);
  }, []);

  const onToggle = useCallback(
    async (plugin: PluginInfo, enabled: boolean): Promise<void> => {
      if (pending) return;
      if (enabled && !plugin.trusted) {
        setTrusting(plugin);
        return;
      }
      setPending(plugin.id);
      try {
        await setEnabled(plugin.id, enabled);
      } finally {
        setPending(null);
      }
    },
    [pending, setEnabled],
  );

  const onToggleBuiltin = useCallback(
    async (player: { id: string }, enabled: boolean): Promise<void> => {
      if (pendingBuiltin) return;
      setPendingBuiltin(player.id);
      try {
        await setBuiltinPlayerEnabled(player.id, enabled);
      } finally {
        setPendingBuiltin(null);
      }
    },
    [pendingBuiltin, setBuiltinPlayerEnabled],
  );

  const confirmTrust = useCallback(async (): Promise<void> => {
    const target = trusting;
    if (!target) return;
    setTrustPending(true);
    try {
      if (await trust(target.id)) {
        const enabled = await setEnabled(target.id, true);
        if (enabled) setTrusting(null);
      }
    } finally {
      setTrustPending(false);
    }
  }, [setEnabled, trust, trusting]);

  const confirmUntrust = useCallback(async (): Promise<void> => {
    const target = revoking;
    if (!target) return;
    setUntrustPending(true);
    try {
      if (await untrust(target.id)) {
        toast.show(t('plugins.trust.revokedToast', { name: target.name }));
        setRevoking(null);
      }
    } finally {
      setUntrustPending(false);
    }
  }, [revoking, toast, untrust]);

  const confirmDelete = useCallback(async (): Promise<void> => {
    const target = deleting;
    if (!target) return;
    setDeletePending(true);
    try {
      if (await remove(target.id)) {
        toast.show(t('plugins.deletedToast', { name: target.name }));
        setDeleting(null);
      }
    } finally {
      setDeletePending(false);
    }
  }, [deleting, remove, toast]);

  const runTest = useCallback(
    async (plugin: PluginInfo): Promise<void> => {
      if (testing) return;
      setTesting(plugin.id);
      try {
        const run = await test(plugin.id);
        if (run) {
          toast.show(
            t('plugins.runToast', {
              result: run.timedOut
                ? t('plugins.runTimeout')
                : run.ok
                  ? t('plugins.runOk')
                  : t('plugins.runFailed'),
            }),
          );
        }
      } finally {
        setTesting(null);
      }
    },
    [test, testing, toast],
  );

  const openImport = useCallback((): void => {
    setImportError(null);
    setImportOpen(true);
  }, []);

  const closeImport = useCallback(
    (open: boolean): void => {
      if (!open && importBusy) return;
      setImportOpen(open);
      if (!open) setImportError(null);
    },
    [importBusy],
  );

  const pickImport = useCallback(
    async (kind: PluginImportKind): Promise<void> => {
      if (importBusy) return;
      setImportBusy(kind);
      setImportError(null);
      try {
        const source = kind === 'folder' ? await pickImportFolder() : await pickImportArchive();
        if (!source) return;
        const added = await importPlugins(source);
        if (added === null) return;
        if (added.length > 0) {
          toast.show(t('plugins.import.doneToast', { count: added.length }));
          setImportOpen(false);
        } else {
          toast.show(t('plugins.import.doneNone'));
        }
      } catch (cause) {
        setImportError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        setImportBusy(null);
      }
    },
    [importBusy, importPlugins, pickImportArchive, pickImportFolder, toast],
  );

  return {
    pending,
    pendingBuiltin,
    deleting,
    setDeleting,
    deletePending,
    trusting,
    setTrusting,
    trustPending,
    revoking,
    setRevoking,
    untrustPending,
    importOpen,
    importBusy,
    importError,
    testing,
    editorTarget,
    editorFile,
    editorOpen,
    setEditorOpen,
    editorSession,
    openEditor,
    onToggle,
    onToggleBuiltin,
    confirmTrust,
    confirmUntrust,
    confirmDelete,
    runTest,
    openImport,
    closeImport,
    pickImport,
  };
}
