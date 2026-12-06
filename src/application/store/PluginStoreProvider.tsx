import { useEffect, useState, type ReactNode } from 'react';

import type { PluginPort } from '../ports';
import { PluginStoreContext } from './PluginStoreContext';
import { createPluginStore } from './pluginStore';

export function PluginStoreProvider({ ipc, children }: { ipc: PluginPort; children: ReactNode }) {
  const [store] = useState(() => createPluginStore({ ipc }));

  useEffect(() => store.start(), [store]);

  return <PluginStoreContext.Provider value={store}>{children}</PluginStoreContext.Provider>;
}
