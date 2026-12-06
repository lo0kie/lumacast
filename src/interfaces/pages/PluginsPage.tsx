import { Download, FolderOpen, Plus, RefreshCw } from 'lucide-react';
import { lazy, Suspense } from 'react';
import { useShallow } from 'zustand/react/shallow';

import { useAppStore, usePluginStore } from '@/application/store';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { ConfirmActionDialog } from '@/interfaces/components/ConfirmActionDialog';
import { PageHeader } from '@/interfaces/components/PageHeader';
import { PluginFormDialog } from '@/interfaces/components/PluginFormDialog';
import { PluginImportDialog } from '@/interfaces/components/PluginImportDialog';
import { PluginTypeDialog } from '@/interfaces/components/PluginTypeDialog';
import { BuiltinPlayersSection } from '@/interfaces/components/plugins/BuiltinPlayersSection';
import { PluginListSection } from '@/interfaces/components/plugins/PluginListSection';
import { SectionHeading } from '@/interfaces/components/SectionHeading';
import { usePluginDialogs } from '@/interfaces/hooks/usePluginDialogs';
import { usePluginFormSession } from '@/interfaces/hooks/usePluginFormSession';

// CodeMirror 很重，只有真正打开编辑器时才加载。
const ScriptEditorDialog = lazy(() =>
  import('@/interfaces/components/ScriptEditorDialog').then((module) => ({
    default: module.ScriptEditorDialog,
  })),
);

export function PluginsPage() {
  const plugins = usePluginStore((state) => state.plugins);
  const pluginsLoading = usePluginStore((state) => state.loading);
  const runtime = usePluginStore((state) => state.runtime);
  // 动作引用在 store 生命周期内稳定，组合订阅不会产生额外重渲染。
  const {
    reload: reloadPlugins,
    setEnabled: setPluginEnabled,
    setBuiltinPlayerEnabled,
    pickExecutable,
    save: savePlugin,
    remove: removePlugin,
    readDraft: readPluginDraft,
    openDirectory: openPluginsDir,
    trust: trustPlugin,
    untrust: untrustPlugin,
    import: importPlugins,
    test: testPlugin,
    pickImportFolder,
    pickImportArchive,
  } = usePluginStore(
    useShallow((state) => ({
      reload: state.reload,
      setEnabled: state.setEnabled,
      setBuiltinPlayerEnabled: state.setBuiltinPlayerEnabled,
      pickExecutable: state.pickExecutable,
      save: state.save,
      remove: state.remove,
      readDraft: state.readDraft,
      openDirectory: state.openDirectory,
      trust: state.trust,
      untrust: state.untrust,
      import: state.import,
      test: state.test,
      pickImportFolder: state.pickImportFolder,
      pickImportArchive: state.pickImportArchive,
    })),
  );
  const players = useAppStore((state) => state.status?.players);

  const dialogs = usePluginDialogs({
    setEnabled: setPluginEnabled,
    setBuiltinPlayerEnabled,
    trust: trustPlugin,
    untrust: untrustPlugin,
    remove: removePlugin,
    test: testPlugin,
    importPlugins,
    pickImportFolder,
    pickImportArchive,
  });

  const form = usePluginFormSession({
    readDraft: readPluginDraft,
    save: savePlugin,
    onSaved: (id, editFile) => {
      // 「保存后打开编辑器」只在表单带了目标文件时才发生（新插件先落盘再开）。
      if (editFile) dialogs.openEditor(id, editFile);
    },
  });

  const enabledCount = plugins.reduce((count, plugin) => count + Number(plugin.enabled), 0);
  const builtinPlayers = (players ?? []).filter((adapter) => adapter.source === 'builtin');
  const builtinEnabled = builtinPlayers.reduce(
    (count, player) => count + Number(player.enabled),
    0,
  );

  return (
    <div className="page-body">
      <PageHeader
        title={t('plugins.title')}
        actions={
          <>
            <Button
              variant="primary"
              size="sm"
              icon={<Plus className="h-3.5 w-3.5" aria-hidden="true" />}
              onClick={form.openAdd}
            >
              {t('plugins.add')}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              icon={<Download className="h-3.5 w-3.5" aria-hidden="true" />}
              onClick={dialogs.openImport}
            >
              {t('plugins.import.title')}
            </Button>
            <Button variant="secondary" size="sm" onClick={() => void openPluginsDir()}>
              <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
              {t('plugins.openFolder')}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              loading={pluginsLoading}
              icon={<RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />}
              onClick={() => void reloadPlugins()}
            >
              {t('plugins.reload')}
            </Button>
          </>
        }
      />

      <BuiltinPlayersSection
        players={builtinPlayers}
        enabledCount={builtinEnabled}
        busy={dialogs.pendingBuiltin !== null}
        onToggle={(player, enabled) => void dialogs.onToggleBuiltin(player, enabled)}
      />

      <section className="panel-group" aria-labelledby="plugins-list-title">
        <SectionHeading
          id="plugins-list-title"
          title={t('plugins.listTitle')}
          meta={t('plugins.enabledCount', { enabled: enabledCount, total: plugins.length })}
        />
        <PluginListSection
          plugins={plugins}
          loading={pluginsLoading}
          pending={dialogs.pending !== null}
          testing={dialogs.testing}
          onToggle={(plugin, enabled) => void dialogs.onToggle(plugin, enabled)}
          onTest={(plugin) => void dialogs.runTest(plugin)}
          onOpenEditor={(plugin) => {
            dialogs.openEditor(plugin.id);
          }}
          onEdit={(plugin) => void form.openEdit(plugin)}
          onRevoke={dialogs.setRevoking}
          onDelete={dialogs.setDeleting}
        />
      </section>

      <PluginTypeDialog
        key={`type-${String(form.typeSession)}`}
        open={form.typeOpen}
        onOpenChange={form.setTypeOpen}
        onSelect={form.chooseKind}
      />

      <PluginFormDialog
        key={`form-${String(form.formSession)}`}
        open={form.formOpen}
        kind={form.formKind}
        value={form.formValue}
        events={runtime?.events ?? []}
        saving={form.formSaving}
        error={form.formError}
        onOpenChange={form.setFormOpen}
        onSubmit={form.submitForm}
        onPickExecutable={pickExecutable}
      />

      {dialogs.editorTarget ? (
        <Suspense fallback={null}>
          <ScriptEditorDialog
            key={`editor-${String(dialogs.editorSession)}`}
            open={dialogs.editorOpen}
            pluginId={dialogs.editorTarget}
            initialFile={dialogs.editorFile}
            onOpenChange={dialogs.setEditorOpen}
          />
        </Suspense>
      ) : null}

      <ConfirmActionDialog
        open={dialogs.deleting !== null}
        title={t('plugins.deleteTitle', { name: dialogs.deleting?.name ?? '' })}
        description={t('plugins.deleteDescription')}
        confirmLabel={t('plugins.delete')}
        tone="danger"
        pending={dialogs.deletePending}
        onDismiss={() => {
          dialogs.setDeleting(null);
        }}
        onConfirm={dialogs.confirmDelete}
      />

      <ConfirmActionDialog
        open={dialogs.trusting !== null}
        title={t('plugins.trust.title', { name: dialogs.trusting?.name ?? '' })}
        description={t('plugins.trust.description')}
        confirmLabel={t('plugins.trust.confirm')}
        pending={dialogs.trustPending}
        onDismiss={() => {
          dialogs.setTrusting(null);
        }}
        onConfirm={dialogs.confirmTrust}
      />

      <ConfirmActionDialog
        open={dialogs.revoking !== null}
        title={t('plugins.trust.revokeTitle', { name: dialogs.revoking?.name ?? '' })}
        description={t('plugins.trust.revokeDescription')}
        confirmLabel={t('plugins.trust.revoke')}
        pending={dialogs.untrustPending}
        onDismiss={() => {
          dialogs.setRevoking(null);
        }}
        onConfirm={dialogs.confirmUntrust}
      />

      <PluginImportDialog
        open={dialogs.importOpen}
        busy={dialogs.importBusy}
        error={dialogs.importError}
        onOpenChange={dialogs.closeImport}
        onPick={(kind) => void dialogs.pickImport(kind)}
      />
    </div>
  );
}
