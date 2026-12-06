import { Toast as ToastPrimitive } from 'radix-ui';
import { AlertCircle, CheckCircle2, Download, Info, RotateCw, X } from 'lucide-react';
import { lazy, Suspense, useCallback, useMemo, useRef, useState, type ReactNode } from 'react';

import { useAppStore, usePluginStore } from '@/application/store';
import type { UpdateStatus } from '@/domain/models';
import { UI } from '@/config/app';
import { t } from '@/i18n';
import { ToastApiContext } from '@/interfaces/hooks/useToast';

import { Button } from './Button';
import { ProgressBar } from './ProgressBar';
import { Tooltip } from './Tooltip';

interface QueuedToast {
  id: number;
  message: string;
}

// Release notes can be long and pull in the Markdown renderer, so keep both
// out of the main bundle until the user asks to read them.
const UpdateNotesDialog = lazy(() =>
  import('./UpdateNotesDialog').then((module) => ({ default: module.UpdateNotesDialog })),
);

/**
 * 全局浮动消息。
 *
 * 页面里不再插入固定的错误条：任何页面级失败都由这里以 Toast 呈现，
 * 不占布局、不随页面切换残留，也不会因为 KeepAlive 同时挂载多页而重复显示。
 *
 * 操作成功也走这里，但只保留最近三条，避免连续操作时把屏幕堆满。
 */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<QueuedToast[]>([]);
  const nextId = useRef(0);

  const show = useCallback((message: string) => {
    nextId.current += 1;
    const id = nextId.current;
    setItems((current) => [...current.slice(-2), { id, message }]);
  }, []);

  const dismiss = useCallback((id: number) => {
    setItems((current) => current.filter((item) => item.id !== id));
  }, []);

  const api = useMemo(() => ({ show }), [show]);

  return (
    <ToastApiContext.Provider value={api}>
      <ToastPrimitive.Provider swipeDirection="right" duration={UI.toastDurationMs}>
        {children}
        {items.map((item) => (
          <ToastItem
            key={item.id}
            icon={<CheckCircle2 className="toast-icon text-accent-text" aria-hidden="true" />}
            message={item.message}
            tone="accent"
            onDismiss={() => {
              dismiss(item.id);
            }}
          />
        ))}
        <ToastPrimitive.Viewport className="toast-viewport" />
      </ToastPrimitive.Provider>
    </ToastApiContext.Provider>
  );
}

interface ToastItemProps {
  icon: ReactNode;
  message: ReactNode;
  tone?: 'danger' | 'accent';
  /** `Infinity` 表示不自动关闭，用于需要用户操作的更新提示。 */
  duration?: number;
  children?: ReactNode;
  onDismiss: () => void;
}

function ToastItem({
  icon,
  message,
  tone = 'danger',
  duration,
  children,
  onDismiss,
}: ToastItemProps) {
  return (
    <ToastPrimitive.Root
      defaultOpen
      type="foreground"
      duration={duration}
      onOpenChange={(open) => {
        if (!open) onDismiss();
      }}
      className={`toast-root toast-root--${tone}`}
    >
      {icon}
      <div className="toast-body">
        <ToastPrimitive.Description className="toast-message selectable">
          {message}
        </ToastPrimitive.Description>
        {children}
      </div>
      <Tooltip label={t('common.close')} side="left">
        <ToastPrimitive.Close asChild>
          <button type="button" className="toast-close focus-ring" aria-label={t('common.close')}>
            <X className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </ToastPrimitive.Close>
      </Tooltip>
    </ToastPrimitive.Root>
  );
}

/**
 * 把 store 里的页面级错误接到 Toast 上。
 *
 * store 仍保留错误字符串，供需要读取的页面使用；Toast 关闭时调用对应的
 * `clearError`，两边状态保持一致。
 */
export function AppErrorToasts() {
  // 分别订阅：应用错误与插件错误互不触发重渲染。
  const error = useAppStore((state) => state.error);
  const clearError = useAppStore((state) => state.clearError);
  const pluginError = usePluginStore((state) => state.error);
  const clearPluginError = usePluginStore((state) => state.clearError);

  return (
    <>
      {error ? (
        <ToastItem
          key={error}
          icon={<AlertCircle className="toast-icon text-danger" aria-hidden="true" />}
          message={error}
          onDismiss={clearError}
        />
      ) : null}
      {pluginError ? (
        <ToastItem
          key={pluginError}
          icon={<AlertCircle className="toast-icon text-danger" aria-hidden="true" />}
          message={pluginError}
          onDismiss={clearPluginError}
        />
      ) : null}
    </>
  );
}

/** 更新提示的静态外观：状态决定图标、色调与是否自动关闭。 */
interface UpdateToastChrome {
  icon: ReactNode;
  tone: 'danger' | 'accent';
  /** 需要用户操作的状态不自动关闭。 */
  persistent: boolean;
}

const UPDATE_TOAST_CHROME: Record<UpdateStatus['status'], UpdateToastChrome | null> = {
  idle: null,
  checking: null,
  unavailable: {
    icon: <Info className="toast-icon text-accent-text" aria-hidden="true" />,
    tone: 'danger',
    persistent: false,
  },
  'up-to-date': {
    icon: <CheckCircle2 className="toast-icon text-accent-text" aria-hidden="true" />,
    tone: 'accent',
    persistent: false,
  },
  available: {
    icon: <Download className="toast-icon text-accent-text" aria-hidden="true" />,
    tone: 'accent',
    persistent: true,
  },
  downloading: {
    icon: <Download className="toast-icon text-accent-text" aria-hidden="true" />,
    tone: 'accent',
    persistent: true,
  },
  ready: {
    icon: <RotateCw className="toast-icon text-accent-text" aria-hidden="true" />,
    tone: 'accent',
    persistent: true,
  },
  error: {
    icon: <AlertCircle className="toast-icon text-danger" aria-hidden="true" />,
    tone: 'danger',
    persistent: false,
  },
};

interface UpdateToastBody {
  message: string;
  actions?: ReactNode;
}

/**
 * 更新检查的全局反馈。
 *
 * 结果不再占用「应用信息」卡片的布局：检查完成、下载进度与安装结果都以
 * 浮动消息呈现；需要用户操作的阶段不自动关闭。外观按状态查表，正文与
 * 按钮在这里按状态补上，避免每加一个阶段就复制一整段 Toast。
 */
export function UpdateToast() {
  const update = useAppStore((state) => state.updates.status);
  const install = useAppStore((state) => state.updates.install);
  const cancel = useAppStore((state) => state.updates.cancel);
  const restart = useAppStore((state) => state.updates.restart);
  const openExternal = useAppStore((state) => state.openExternal);
  const [notesOpen, setNotesOpen] = useState(false);

  const chrome = UPDATE_TOAST_CHROME[update.status];
  if (!chrome) return null;

  const notes = update.status === 'available' ? (update.notes?.trim() ?? '') : '';
  const body = updateToastBody(update, {
    install: () => void install().catch(() => undefined),
    cancel: () => void cancel(),
    restart: () => void restart(),
    openNotes: () => {
      setNotesOpen(true);
    },
    notesAvailable: notes.length > 0,
  });
  if (!body) return null;

  return (
    <>
      <ToastItem
        key={update.status}
        icon={chrome.icon}
        message={body.message}
        tone={chrome.tone}
        {...(chrome.persistent ? { duration: Number.POSITIVE_INFINITY } : {})}
        onDismiss={() => undefined}
      >
        {body.actions}
      </ToastItem>
      {notesOpen && notes ? (
        <Suspense fallback={null}>
          <UpdateNotesDialog
            open={notesOpen}
            onOpenChange={setNotesOpen}
            version={update.status === 'available' ? update.version : ''}
            notes={notes}
            onOpenLink={openExternal}
          />
        </Suspense>
      ) : null}
    </>
  );
}

interface UpdateToastActions {
  install: () => void;
  cancel: () => void;
  restart: () => void;
  openNotes: () => void;
  /** 该版本是否带了发布说明。 */
  notesAvailable: boolean;
}

/** 每个阶段要说的话与要给的按钮。 */
function updateToastBody(
  update: UpdateStatus,
  actions: UpdateToastActions,
): UpdateToastBody | null {
  switch (update.status) {
    case 'unavailable':
      return { message: t('about.updateUnavailable') };
    case 'up-to-date':
      return { message: t('about.updateUpToDate') };
    case 'available':
      return {
        message: t('about.updateAvailable', { version: update.version }),
        actions: (
          <div className="toast-actions">
            {actions.notesAvailable ? (
              <Button variant="ghost" size="sm" onClick={actions.openNotes}>
                {t('about.updateNotes')}
              </Button>
            ) : null}
            <Button size="sm" onClick={actions.install}>
              {t('about.updateDownload')}
            </Button>
          </div>
        ),
      };
    case 'downloading': {
      const percent = update.total
        ? Math.min(100, Math.round((update.downloaded / update.total) * 100))
        : null;
      return {
        message:
          percent === null
            ? t('about.updateDownloadingUnknown')
            : t('about.updateDownloading', { percent }),
        actions: (
          <>
            {percent === null ? null : <ProgressBar value={percent} className="toast-progress" />}
            <div className="toast-actions">
              <Button variant="ghost" size="sm" onClick={actions.cancel}>
                {t('about.updateCancel')}
              </Button>
            </div>
          </>
        ),
      };
    }
    case 'ready':
      return {
        message: t('about.updateReady', { version: update.version }),
        actions: (
          <div className="toast-actions">
            <Button size="sm" onClick={actions.restart}>
              {t('about.updateRestart')}
            </Button>
          </div>
        ),
      };
    case 'error':
      return { message: t('about.updateFailed', { message: update.message }) };
    default:
      // idle / checking 不展示任何提示，由 `chrome` 表拦在前面。
      return null;
  }
}
