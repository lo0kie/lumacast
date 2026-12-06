import { describe, expect, it } from 'vitest';

import { createMockIpc } from '@/infrastructure/ipc/mockClient';

describe('built-in players', () => {
  it('lists built-in adapters separately from plugins', async () => {
    const ipc = createMockIpc();

    const plugins = await ipc.listPlugins();
    expect(plugins.map((plugin) => plugin.id)).not.toContain('lumacast.mpv');

    const builtin = (await ipc.getStatus()).players.filter(
      (adapter) => adapter.source === 'builtin',
    );
    expect(builtin.map((adapter) => adapter.id)).toEqual(['builtin:browser']);
    expect(builtin.every((adapter) => adapter.enabled)).toBe(true);
  });

  it('switches the built-in receiver adapter', async () => {
    const ipc = createMockIpc();

    await ipc.setBuiltinPlayerEnabled('builtin:browser', false);
    let players = (await ipc.getStatus()).players;
    expect(players.find((adapter) => adapter.id === 'builtin:browser')?.enabled).toBe(false);

    await ipc.setBuiltinPlayerEnabled('builtin:browser', true);
    players = (await ipc.getStatus()).players;
    expect(players.find((adapter) => adapter.id === 'builtin:browser')?.enabled).toBe(true);
  });
});

describe('saving plugins from the in-app form', () => {
  const draft = (id: string, playerId = 'vlc') => ({
    existingId: null as string | null,
    id,
    name: 'VLC 播放器',
    version: '1.0.0',
    description: '用 VLC 的 HTTP 接口播放',
    entry: '',
    args: [] as string[],
    events: [] as string[],
    players: [
      {
        id: playerId,
        name: 'VLC',
        transport: 'vlc_http' as const,
        entry: '',
        executable: 'vlc',
        args: [] as string[],
        proxy: false,
      },
    ],
  });

  it('adds a player-only plugin and its adapter', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.test.vlc';

    const plugins = await ipc.savePlugin(draft(id));
    const saved = plugins.find((plugin) => plugin.id === id);
    expect(saved).toMatchObject({ name: 'VLC 播放器', players: ['VLC'] });
    // Imported and newly created plugins stay off until the user trusts and
    // enables them.
    expect(saved?.enabled).toBe(false);
    expect(saved?.trusted).toBe(false);

    expect((await ipc.getStatus()).players.some((entry) => entry.id === `plugin:${id}:vlc`)).toBe(
      false,
    );

    await ipc.trustPlugin(id);
    await ipc.setPluginEnabled(id, true);
    const adapter = (await ipc.getStatus()).players.find(
      (entry) => entry.id === `plugin:${id}:vlc`,
    );
    expect(adapter).toMatchObject({ transport: 'vlc_http', executable: 'vlc', source: 'plugin' });

    await ipc.deletePlugin(id);
  });

  it('keeps built-in adapters when saving a new plugin', async () => {
    const ipc = createMockIpc();
    const before = (await ipc.getStatus()).players.map((entry) => entry.id);
    expect(before).toContain('builtin:browser');

    await ipc.savePlugin(draft('lookie.test.builtin'));

    const after = (await ipc.getStatus()).players.map((entry) => entry.id);
    expect(after).toContain('builtin:browser');
  });

  it('round-trips a draft and updates it in place', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.test.roundtrip';
    await ipc.savePlugin(draft(id));
    await ipc.trustPlugin(id);
    await ipc.setPluginEnabled(id, true);

    const loaded = await ipc.readPluginDraft(id);
    expect(loaded).toMatchObject({ id, existingId: id, name: 'VLC 播放器' });

    const plugins = await ipc.savePlugin({
      ...draft(id),
      existingId: id,
      name: 'VLC 播放器（改）',
    });
    expect(plugins.find((plugin) => plugin.id === id)?.name).toBe('VLC 播放器（改）');
    expect(
      (await ipc.getStatus()).players.filter((entry) => entry.id.startsWith(`plugin:${id}:`)),
    ).toHaveLength(1);

    await ipc.deletePlugin(id);
  });

  it('removes adapters when a plugin is distrusted', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.test.untrust';
    await ipc.savePlugin(draft(id));
    await ipc.trustPlugin(id);
    await ipc.setPluginEnabled(id, true);
    expect((await ipc.getStatus()).players.some((entry) => entry.id === `plugin:${id}:vlc`)).toBe(
      true,
    );

    await ipc.untrustPlugin(id);
    expect((await ipc.getStatus()).players.some((entry) => entry.id === `plugin:${id}:vlc`)).toBe(
      false,
    );

    await ipc.deletePlugin(id);
  });

  it('removes the plugin and its adapters on delete', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.test.delete';
    await ipc.savePlugin(draft(id));

    const plugins = await ipc.deletePlugin(id);
    expect(plugins.some((plugin) => plugin.id === id)).toBe(false);
    expect(
      (await ipc.getStatus()).players.some((entry) => entry.id.startsWith(`plugin:${id}:`)),
    ).toBe(false);
  });

  it('does not expose a draft for unknown plugins', async () => {
    const ipc = createMockIpc();
    expect(await ipc.readPluginDraft('builtin:browser')).toBeNull();
  });

  it('reads and writes plugin scripts', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.test.files';
    await ipc.savePlugin(draft(id));

    expect(await ipc.listPluginFiles(id)).toEqual([]);
    await ipc.writePluginFile(id, 'player.ps1', 'Write-Output 1');
    expect(await ipc.listPluginFiles(id)).toEqual(['player.ps1']);
    expect(await ipc.readPluginFile(id, 'player.ps1')).toBe('Write-Output 1');

    await expect(ipc.writePluginFile(id, 'plugin.json', '{}')).rejects.toThrow();

    await ipc.deletePlugin(id);
    expect(await ipc.listPluginFiles(id)).toEqual([]);
  });

  it('generates an id from the name when the form leaves it blank', async () => {
    const ipc = createMockIpc();
    const plugins = await ipc.savePlugin({ ...draft(''), id: '', name: 'Living Room TV' });
    const saved = plugins.find((plugin) => plugin.name === 'Living Room TV');
    expect(saved?.id).toBe('living-room-tv');

    // A second plugin with the same name gets a distinct id.
    const again = await ipc.savePlugin({ ...draft(''), id: '', name: 'Living Room TV' });
    const ids = again.filter((plugin) => plugin.name === 'Living Room TV').map((p) => p.id);
    expect(ids).toHaveLength(2);
    expect(ids[0]).not.toBe(ids[1]);
  });

  it('rejects a plugin that both subscribes and provides players', async () => {
    const ipc = createMockIpc();
    await expect(
      ipc.savePlugin({
        ...draft('lookie.test.mixed'),
        events: ['playback.started'],
        entry: 'main.ps1',
      }),
    ).rejects.toThrow('不能同时');
  });

  it('asks for trust before the first enable and can run a test afterwards', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.webhook';

    await expect(ipc.setPluginEnabled(id, true)).rejects.toThrow('信任');
    await ipc.trustPlugin(id);
    const enabled = await ipc.setPluginEnabled(id, true);
    expect(enabled.find((plugin) => plugin.id === id)?.enabled).toBe(true);

    const tested = await ipc.testPlugin(id);
    expect(tested.lastRun?.ok).toBe(true);
    expect(tested.lastRun?.event).toBe('playback.started');

    // Revoking trust disables the plugin and requires confirmation again.
    const revoked = await ipc.untrustPlugin(id);
    const plugin = revoked.find((entry) => entry.id === id);
    expect(plugin?.trusted).toBe(false);
    expect(plugin?.enabled).toBe(false);
    await expect(ipc.setPluginEnabled(id, true)).rejects.toThrow('信任');
  });

  it('handshakes a player plugin without casting', async () => {
    const ipc = createMockIpc();
    const id = 'lookie.test.player';
    await ipc.savePlugin({
      ...draft(id, 'proto'),
      players: [
        {
          id: 'proto',
          name: 'Proto',
          transport: 'plugin',
          entry: 'proto.ps1',
          executable: '',
          args: [],
          proxy: false,
        },
      ],
    });
    await ipc.trustPlugin(id);
    await ipc.setPluginEnabled(id, true);

    const tested = await ipc.testPlugin(id);
    expect(tested.lastRun?.event).toBe('snapshot');
    expect(tested.lastRun?.ok).toBe(true);
    expect(tested.lastRun?.stdout).toContain('Proto');

    await ipc.deletePlugin(id);
  });

  it('describes every subscribable event', async () => {
    const ipc = createMockIpc();
    const runtime = await ipc.getPluginRuntime();
    expect(runtime.events.map((event) => event.name)).toContain('playback.started');
    expect(runtime.events.every((event) => event.description.length > 0)).toBe(true);
  });
});
