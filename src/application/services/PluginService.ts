import type { AppStatus, PluginDraft, PluginInfo, PluginRuntimeInfo } from '@/domain/models';

import type { PluginPort } from '../ports';

export class PluginService {
  constructor(private readonly port: PluginPort) {}

  list(): Promise<PluginInfo[]> {
    return this.port.listPlugins();
  }

  reload(): Promise<PluginInfo[]> {
    return this.port.reloadPlugins();
  }

  setEnabled(id: string, enabled: boolean): Promise<PluginInfo[]> {
    return this.port.setPluginEnabled(id, enabled);
  }

  trust(id: string): Promise<PluginInfo[]> {
    return this.port.trustPlugin(id);
  }

  untrust(id: string): Promise<PluginInfo[]> {
    return this.port.untrustPlugin(id);
  }

  import(source: string): Promise<PluginInfo[]> {
    return this.port.importPlugin(source);
  }

  test(id: string): Promise<PluginInfo> {
    return this.port.testPlugin(id);
  }

  pickFolder(): Promise<string | null> {
    return this.port.pickPluginFolder();
  }

  pickArchive(): Promise<string | null> {
    return this.port.pickPluginArchive();
  }

  save(draft: PluginDraft): Promise<PluginInfo[]> {
    return this.port.savePlugin(draft);
  }

  remove(id: string): Promise<PluginInfo[]> {
    return this.port.deletePlugin(id);
  }

  readDraft(id: string): Promise<PluginDraft | null> {
    return this.port.readPluginDraft(id);
  }

  listFiles(id: string): Promise<string[]> {
    return this.port.listPluginFiles(id);
  }

  readFile(id: string, path: string): Promise<string> {
    return this.port.readPluginFile(id, path);
  }

  writeFile(id: string, path: string, content: string): Promise<PluginInfo[]> {
    return this.port.writePluginFile(id, path, content);
  }

  directory(): Promise<string> {
    return this.port.getPluginsDir();
  }

  openDirectory(): Promise<string> {
    return this.port.openPluginsDir();
  }

  runtime(): Promise<PluginRuntimeInfo> {
    return this.port.getPluginRuntime();
  }

  setBuiltinPlayerEnabled(id: string, enabled: boolean): Promise<AppStatus> {
    return this.port.setBuiltinPlayerEnabled(id, enabled);
  }

  pickExecutable(): Promise<string | null> {
    return this.port.pickPlayerExecutable();
  }
}
