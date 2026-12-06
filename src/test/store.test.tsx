import { act, render, waitFor } from '@testing-library/react';
import { StrictMode } from 'react';
import { describe, expect, it } from 'vitest';

import type { StoragePort } from '@/application/ports';
import { AppStoreProvider, useAppStore } from '@/application/store';
import { DEFAULT_PREFERENCES } from '@/domain/defaults';
import type { Preferences } from '@/domain/models';
import { createMockIpc } from '@/infrastructure/ipc/mockClient';

const storage: StoragePort = {
  get: () => Promise.resolve(null),
  set: () => Promise.resolve(),
  remove: () => Promise.resolve(),
};

describe('AppStoreProvider', () => {
  it('keeps action references stable across status updates', async () => {
    const ipc = createMockIpc();
    let initialRefresh: (() => Promise<void>) | null = null;
    let refresh: (() => Promise<void>) | null = null;

    function Probe() {
      const store = useAppStore();
      initialRefresh ??= store.refresh;
      refresh = store.refresh;
      return null;
    }

    render(
      <AppStoreProvider ipc={ipc} storage={storage}>
        <Probe />
      </AppStoreProvider>,
    );

    await waitFor(() => {
      expect(refresh).not.toBeNull();
    });

    await act(async () => {
      await refresh?.();
    });

    expect(initialRefresh).toBe(refresh);
  });

  it('only re-renders selector subscribers when their slice changes', async () => {
    const ipc = createMockIpc();
    let loaded = false;
    let save: ((preferences: Preferences) => void) | null = null;
    let renders = 0;

    function BootstrapProbe() {
      const status = useAppStore((state) => state.status);
      loaded = status !== null;
      return null;
    }

    function SliceProbe() {
      const error = useAppStore((state) => state.error);
      renders += 1;
      return <span>{String(error)}</span>;
    }

    function ActionsProbe() {
      save = useAppStore((state) => state.savePreferences);
      return null;
    }

    // StrictMode 会挂载、清理、再挂载一次 start()，这里同时覆盖该生命周期。
    render(
      <StrictMode>
        <AppStoreProvider ipc={ipc} storage={storage}>
          <BootstrapProbe />
          <SliceProbe />
          <ActionsProbe />
        </AppStoreProvider>
      </StrictMode>,
    );

    await waitFor(() => {
      expect(loaded).toBe(true);
      expect(save).not.toBeNull();
    });

    const before = renders;
    act(() => {
      save?.({ ...DEFAULT_PREFERENCES, language: 'system' });
    });

    // 偏好变化不应波及只订阅 error 的组件。
    expect(renders).toBe(before);
  });
});
