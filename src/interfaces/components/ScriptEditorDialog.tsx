import { FileCode2, FilePlus2, Save } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import CodeMirror, { EditorView } from '@uiw/react-codemirror';
import { json } from '@codemirror/lang-json';
import { javascript } from '@codemirror/lang-javascript';
import { python } from '@codemirror/lang-python';
import { StreamLanguage } from '@codemirror/language';
import { powerShell } from '@codemirror/legacy-modes/mode/powershell';

import { usePluginStore } from '@/application/store';
import { t } from '@/i18n';
import { cn } from '@/interfaces/lib/cn';

import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { DialogHeader, DialogShell } from './DialogShell';
import { ScrollArea, ViewportScrollbars } from './ScrollArea';
import { TextInput } from './TextInput';
import { Tooltip } from './Tooltip';

/** Picks a language extension from the file name; plain text otherwise. */
function languageFor(path: string) {
  const extension = path.split('.').pop()?.toLowerCase() ?? '';
  switch (extension) {
    case 'json':
      return [json()];
    case 'js':
    case 'mjs':
    case 'cjs':
    case 'ts':
      return [javascript({ jsx: false, typescript: extension === 'ts' })];
    case 'py':
      return [python()];
    case 'ps1':
    case 'psm1':
      return [StreamLanguage.define(powerShell)];
    default:
      return [];
  }
}

const EDITOR_FONT = 'var(--font-family-mono, ui-monospace, SFMono-Regular, monospace)';

/** Editor chrome that follows the app's light/dark tokens. */
const darkTheme = EditorView.theme(
  {
    '&': { backgroundColor: 'transparent', color: 'var(--fg)', fontSize: '12.5px' },
    '.cm-content': { fontFamily: EDITOR_FONT },
    '.cm-gutters': { backgroundColor: 'transparent', color: 'var(--muted)', border: 'none' },
    '.cm-activeLine': { backgroundColor: 'rgb(255 255 255 / 0.04)' },
    '.cm-activeLineGutter': { backgroundColor: 'transparent' },
    '.cm-selectionBackground, &.cm-focused .cm-selectionBackground': {
      backgroundColor: 'rgb(255 255 255 / 0.12)',
    },
    '.cm-cursor': { borderLeftColor: 'var(--fg)' },
  },
  { dark: true },
);

const lightTheme = EditorView.theme(
  {
    '&': { backgroundColor: 'transparent', color: 'var(--fg)', fontSize: '12.5px' },
    '.cm-content': { fontFamily: EDITOR_FONT },
    '.cm-gutters': { backgroundColor: 'transparent', color: 'var(--muted)', border: 'none' },
    '.cm-activeLine': { backgroundColor: 'rgb(0 0 0 / 0.04)' },
    '.cm-activeLineGutter': { backgroundColor: 'transparent' },
    '.cm-cursor': { borderLeftColor: 'var(--fg)' },
  },
  { dark: false },
);

interface ScriptEditorDialogProps {
  open: boolean;
  /** The plugin whose folder is edited. Stays set while the close animation plays. */
  pluginId: string;
  /** File to open first; falls back to the first editable file in the folder. */
  initialFile?: string | null;
  onOpenChange: (open: boolean) => void;
}

/**
 * In-app editor for a plugin folder.
 *
 * `DialogShell` keeps the Radix content a direct child of the portal so its
 * presence wrapper can wait for the closing animation.
 * Callers remount this per opening (`key`), which starts from a clean state.
 */
export function ScriptEditorDialog({
  open,
  pluginId,
  initialFile,
  onOpenChange,
}: ScriptEditorDialogProps) {
  const listFiles = usePluginStore((state) => state.listFiles);
  const readFile = usePluginStore((state) => state.readFile);
  const writeFile = usePluginStore((state) => state.writeFile);
  const [path, setPath] = useState('');
  const [content, setContent] = useState('');
  const [files, setFiles] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const loadRequest = useRef(0);
  const [saving, setSaving] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [discardOpen, setDiscardOpen] = useState(false);
  const editorHostRef = useRef<HTMLDivElement>(null);
  const pendingActionRef = useRef<(() => void) | null>(null);

  const themeIsDark = document.documentElement.dataset['theme'] === 'dark';
  const extensions = useMemo(() => languageFor(path), [path]);

  useEffect(() => {
    // The dialog is remounted per opening, so late results can only belong to
    // this plugin; React 19 ignores state writes after unmount.
    const load = async (): Promise<void> => {
      const list = await listFiles(pluginId);
      setFiles(list);
      // The caller names the file it wants (e.g. the entry script just
      // created); otherwise open the first editable one.
      const wanted = initialFile?.trim();
      const first =
        (wanted && list.includes(wanted) ? wanted : undefined) ??
        list.find((file) => file !== 'plugin.json') ??
        undefined;
      if (first) {
        const text = await readFile(pluginId, first);
        if (text !== null) {
          setPath(first);
          setContent(text);
        }
      } else if (wanted) {
        // The entry file the form asked for does not exist yet (for example a
        // mock backend): start a blank one so saving creates it.
        setPath(wanted);
        setContent('');
        setDirty(true);
      }
      setLoading(false);
    };
    void load();
  }, [pluginId, initialFile, listFiles, readFile]);

  const loadFile = async (next: string): Promise<void> => {
    const request = ++loadRequest.current;
    setError(null);
    const text = await readFile(pluginId, next);
    // 快速切换文件时，只接受最后一次请求的结果。
    if (request !== loadRequest.current) return;
    if (text === null) return;
    setPath(next);
    setContent(text);
    setDirty(false);
  };

  const requestDiscard = (action: () => void): void => {
    if (!dirty) {
      action();
      return;
    }
    pendingActionRef.current = action;
    setDiscardOpen(true);
  };

  const handleOpenChange = (nextOpen: boolean): void => {
    if (saving) return;
    if (nextOpen) {
      onOpenChange(true);
      return;
    }
    requestDiscard(() => {
      onOpenChange(false);
    });
  };

  const save = async (): Promise<void> => {
    const target = path.trim();
    if (!target) {
      setError(t('plugins.editor.errors.path'));
      return;
    }
    setSaving(true);
    setError(null);
    const savedContent = content;
    try {
      const ok = await writeFile(pluginId, target, content);
      if (!ok) {
        setError(t('plugins.editor.errors.saveFailed'));
        return;
      }
      const refreshedFiles = await listFiles(pluginId);
      setFiles(refreshedFiles);
      if (!refreshedFiles.includes(target)) {
        setError(t('plugins.editor.errors.saveFailed'));
        setDirty(true);
        return;
      }
      setContent((current) => {
        if (current === savedContent) setDirty(false);
        return current;
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <DialogShell
        open={open}
        onOpenChange={handleOpenChange}
        locked={saving}
        className="flex h-[min(88dvh,46rem)] w-[min(calc(100vw-1rem),58rem)] flex-col"
      >
        <DialogHeader
          title={t('plugins.editor.title')}
          description={t('plugins.editor.description')}
          closeDisabled={saving}
        />

        <div className="flex min-h-0 flex-1 flex-col sm:flex-row">
          <aside className="flex max-sm:h-32 w-full shrink-0 flex-col border-b border-border sm:w-52 sm:border-r sm:border-b-0">
            <div className="flex items-center justify-between px-3 py-2">
              <span className="text-xs font-medium text-muted">{t('plugins.editor.files')}</span>
              <Tooltip label={t('plugins.editor.newFile')} side="right">
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t('plugins.editor.newFile')}
                  onClick={() => {
                    requestDiscard(() => {
                      setPath('');
                      setContent('');
                      setDirty(false);
                    });
                  }}
                >
                  <FilePlus2 className="h-3.5 w-3.5" aria-hidden="true" />
                </Button>
              </Tooltip>
            </div>
            <ScrollArea className="min-h-0 flex-1">
              <div className="px-1.5 pb-2">
                {loading ? (
                  <p className="px-2 py-1 text-xs text-muted">{t('common.loading')}</p>
                ) : files.length === 0 ? (
                  <p className="px-2 py-1 text-xs leading-relaxed text-muted">
                    {t('plugins.editor.noFiles')}
                  </p>
                ) : (
                  files.map((file) => (
                    <button
                      key={file}
                      type="button"
                      className={cn(
                        'focus-ring flex w-full items-center gap-1.5 rounded-[var(--radius-sm)] px-2 py-1.5 text-left text-xs transition-colors',
                        file === path
                          ? 'bg-accent-soft text-accent-text'
                          : 'text-muted hover:bg-surface-2 hover:text-fg',
                      )}
                      onClick={() => {
                        if (file === path) return;
                        requestDiscard(() => {
                          void loadFile(file);
                        });
                      }}
                    >
                      <FileCode2 className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                      <span className="truncate">{file}</span>
                    </button>
                  ))
                )}
              </div>
            </ScrollArea>
          </aside>

          <div className="flex min-w-0 flex-1 flex-col">
            <div className="px-4 pt-3">
              <label htmlFor="plugin-editor-path" className="text-xs font-medium text-muted">
                {t('plugins.editor.path')}
              </label>
              <div className="mt-1.5 flex items-center gap-2">
                <div className="min-w-0 flex-1">
                  <TextInput
                    id="plugin-editor-path"
                    value={path}
                    placeholder="player.ps1"
                    disabled={saving}
                    onChange={(event) => {
                      setPath(event.target.value);
                      setDirty(true);
                    }}
                  />
                </div>
                <Button
                  variant="primary"
                  size="sm"
                  loading={saving}
                  icon={<Save className="h-3.5 w-3.5" aria-hidden="true" />}
                  onClick={() => {
                    void save();
                  }}
                >
                  {t('plugins.editor.save')}
                </Button>
              </div>
              <p className="pt-1.5 text-xs leading-relaxed text-muted">
                {t('plugins.editor.pathHint')}
              </p>
            </div>

            {error ? (
              <p role="alert" className="px-4 pt-2 text-xs text-danger">
                {error}
              </p>
            ) : null}

            <div
              ref={editorHostRef}
              className="mx-3 mb-2 mt-2 min-h-0 flex-1 overflow-hidden rounded-[var(--radius-sm)] border border-border bg-surface-2/40 sm:mx-4"
            >
              <ViewportScrollbars hostRef={editorHostRef} viewportSelector=".cm-scroller" />
              <CodeMirror
                value={content}
                height="100%"
                theme={themeIsDark ? darkTheme : lightTheme}
                extensions={extensions}
                basicSetup={{ lineNumbers: true, foldGutter: false, highlightActiveLine: true }}
                onChange={(next) => {
                  setContent(next);
                  setDirty(true);
                }}
                style={{ height: '100%' }}
              />
            </div>
            <p className="px-4 pb-3 text-xs text-muted">
              {dirty ? t('plugins.editor.unsaved') : t('plugins.editor.saved')}
            </p>
          </div>
        </div>
      </DialogShell>

      <ConfirmDialog
        open={discardOpen}
        title={t('plugins.editor.discardTitle')}
        description={t('plugins.editor.discardDescription')}
        confirmLabel={t('plugins.editor.discard')}
        tone="danger"
        onOpenChange={(open) => {
          if (!open) pendingActionRef.current = null;
          setDiscardOpen(open);
        }}
        onConfirm={() => {
          const action = pendingActionRef.current;
          pendingActionRef.current = null;
          setDiscardOpen(false);
          action?.();
        }}
      />
    </>
  );
}
