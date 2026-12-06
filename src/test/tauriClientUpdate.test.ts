import { beforeEach, describe, expect, it, vi } from 'vitest';

const updater = vi.hoisted(() => ({
  check: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }));
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch: vi.fn() }));
vi.mock('@tauri-apps/plugin-updater', () => ({
  check: updater.check,
}));

import type { UpdateStatus } from '@/domain/models';
import { createTauriIpc } from '@/infrastructure/ipc/tauriClient';

describe('createTauriIpc update flow', () => {
  beforeEach(() => {
    updater.check.mockReset();
  });

  it('publishes an error state when installation fails', async () => {
    const close = vi.fn().mockResolvedValue(undefined);
    updater.check.mockResolvedValue({
      version: '0.2.0',
      body: null,
      date: null,
      close,
      download: vi.fn().mockRejectedValue(new Error('network down')),
      install: vi.fn(),
    });

    const ipc = createTauriIpc();
    const statuses: UpdateStatus[] = [];
    ipc.subscribeUpdate((status) => statuses.push(status));

    await ipc.checkForUpdate();
    await expect(ipc.installUpdate()).rejects.toThrow('network down');

    expect(statuses.at(-1)).toEqual({ status: 'error', message: 'Error: network down' });
    expect(close).toHaveBeenCalled();
  });

  it('passes the release notes from the manifest through to the UI', async () => {
    updater.check.mockResolvedValue({
      version: '0.2.0',
      body: '## 修复\n\n- 一\n- 二',
      date: '2026-12-06',
      close: vi.fn().mockResolvedValue(undefined),
      download: vi.fn(),
      install: vi.fn(),
    });

    const ipc = createTauriIpc();
    const status = await ipc.checkForUpdate();

    expect(status).toEqual({
      status: 'available',
      version: '0.2.0',
      notes: '## 修复\n\n- 一\n- 二',
      date: '2026-12-06',
    });
  });

  it('does not install when cancellation arrives during download', async () => {
    let resolveDownload: (() => void) | undefined;
    let downloadEntered: () => void = () => undefined;
    const entered = new Promise<void>((resolve) => {
      downloadEntered = resolve;
    });
    const install = vi.fn().mockResolvedValue(undefined);
    const close = vi.fn().mockResolvedValue(undefined);
    updater.check.mockResolvedValue({
      version: '0.2.0',
      body: null,
      date: null,
      close,
      download: vi.fn().mockImplementation(
        () =>
          new Promise<void>((resolve) => {
            resolveDownload = resolve;
            downloadEntered();
          }),
      ),
      install,
    });

    const ipc = createTauriIpc();
    await ipc.checkForUpdate();
    const installing = ipc.installUpdate();
    await entered;
    const cancelled = ipc.cancelUpdate();
    resolveDownload?.();
    await Promise.all([installing, cancelled]);

    expect(install).not.toHaveBeenCalled();
    expect(close).toHaveBeenCalled();
  });

  it('waits for an in-flight install before reporting cancellation', async () => {
    let resolveInstall: (() => void) | undefined;
    const install = vi.fn().mockImplementation(
      () =>
        new Promise<void>((resolve) => {
          resolveInstall = resolve;
        }),
    );
    updater.check.mockResolvedValue({
      version: '0.2.0',
      body: null,
      date: null,
      close: vi.fn().mockResolvedValue(undefined),
      download: vi.fn().mockResolvedValue(undefined),
      install,
    });

    const ipc = createTauriIpc();
    const statuses: UpdateStatus[] = [];
    ipc.subscribeUpdate((status) => statuses.push(status));
    await ipc.checkForUpdate();
    const installing = ipc.installUpdate();
    await new Promise((resolve) => setTimeout(resolve, 0));
    await new Promise((resolve) => setTimeout(resolve, 0));

    let cancelled = false;
    void ipc.cancelUpdate().then(() => {
      cancelled = true;
    });
    await Promise.resolve();
    expect(cancelled).toBe(false);
    expect(statuses.at(-1)?.status).not.toBe('idle');

    resolveInstall?.();
    await installing;
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(cancelled).toBe(true);
    expect(statuses.at(-1)).toEqual({ status: 'idle' });
  });

  it('resets to idle even if closing a cancelled download fails', async () => {
    const close = vi.fn().mockRejectedValue(new Error('already closed'));
    updater.check.mockResolvedValue({
      version: '0.2.0',
      body: null,
      date: null,
      close,
      download: vi.fn(),
      install: vi.fn(),
    });

    const ipc = createTauriIpc();
    const statuses: UpdateStatus[] = [];
    ipc.subscribeUpdate((status) => statuses.push(status));

    await ipc.checkForUpdate();
    await expect(ipc.cancelUpdate()).resolves.toBeUndefined();
    expect(statuses.at(-1)).toEqual({ status: 'idle' });
  });
});
