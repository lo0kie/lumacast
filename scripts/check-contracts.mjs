// 跨语言契约校验：src/contracts/ 是可机器校验的镜像，与 Rust 单一来源对比。
// 覆盖配置标量、事件名、应用元数据、错误码、传输方式、快捷键表、接收页路由等；
// 任一处漂移都会 exit 1，避免两侧常量各自演化。
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  balancedEnd,
  firstDigits,
  pairsFromBody,
  pairsFromRustTuples,
  rustConst,
  rustEnumVariants,
  tsArray,
  tsConstObjectBody,
  tsField,
  tsStringConst,
  toSnake,
} from './contract-parse.mjs';

const rootPath = fileURLToPath(new URL('..', import.meta.url));
const rustRoot = join(rootPath, 'src-tauri', 'src');
const frontendRoot = join(rootPath, 'src');
const errors = [];

// 跨语言契约校验：src/contracts/ 是可机器校验的镜像，与 Rust 单一来源对比。
const contractsDir = join(frontendRoot, 'contracts');
const configSource = await readFile(join(contractsDir, 'config.ts'), 'utf8');
const playerContractSource = await readFile(join(contractsDir, 'player.ts'), 'utf8');
const shortcutContractSource = await readFile(join(contractsDir, 'shortcut.ts'), 'utf8');
const contractsIndexSource = await readFile(join(contractsDir, 'index.ts'), 'utf8');
const rustConfigSource = await readFile(join(rustRoot, 'config.rs'), 'utf8');
const rustErrorSource = await readFile(join(rustRoot, 'error.rs'), 'utf8');
const rustPlayerSource = await readFile(join(rustRoot, 'domain', 'player.rs'), 'utf8');
const rustShortcutSource = await readFile(join(rustRoot, 'domain', 'shortcut.rs'), 'utf8');
const receiverImplSource = await readFile(
  join(rustRoot, 'infrastructure', 'dlna', 'receiver.rs'),
  'utf8',
);
const cargoManifest = await readFile(join(rootPath, 'src-tauri', 'Cargo.toml'), 'utf8');
const tauriConf = JSON.parse(
  await readFile(join(rootPath, 'src-tauri', 'tauri.conf.json'), 'utf8'),
);
const fullTauriConf = JSON.parse(
  await readFile(join(rootPath, 'src-tauri', 'tauri.full.conf.json'), 'utf8'),
);
const packageManifest = JSON.parse(await readFile(join(rootPath, 'package.json'), 'utf8'));

const sharedBody = tsConstObjectBody(configSource, 'SHARED_CONFIG') ?? '';

// 1. 标量配置：contracts/config.ts ↔ config.rs。
const scalarPairs = [
  ['app', 'name', 'APP_NAME'],
  ['device', 'friendlyName', 'DEFAULT_FRIENDLY_NAME'],
  ['device', 'httpPort', 'DEFAULT_HTTP_PORT'],
  ['device', 'friendlyNameMaxLength', 'MAX_FRIENDLY_NAME_LEN'],
  ['device', 'showShortcut', 'DEFAULT_SHOW_SHORTCUT'],
  ['device', 'shortcutMaxLength', 'MAX_SHORTCUT_LEN'],
  ['device', 'udnPrefix', 'UDN_PREFIX'],
  ['plugin', 'dirName', 'PLUGIN_DIR_NAME'],
  ['plugin', 'manifestFile', 'PLUGIN_MANIFEST_FILE'],
  ['plugin', 'stateFile', 'PLUGIN_STATE_FILE'],
  ['volume', 'default', 'DEFAULT_VOLUME'],
  ['volume', 'max', 'MAX_VOLUME'],
  ['playbackSpeed', 'min', 'MIN_PLAYBACK_SPEED'],
  ['playbackSpeed', 'max', 'MAX_PLAYBACK_SPEED'],
  ['mpv', 'executable', 'DEFAULT_MPV_PATH'],
];
for (const [section, tsKey, rustName] of scalarPairs) {
  const sectionBody = tsConstObjectBody(sharedBody, section);
  const tsValue = tsField(sectionBody, tsKey);
  const rustValue = rustConst(rustConfigSource, rustName);
  if (tsValue == null || rustValue == null || tsValue !== rustValue) {
    errors.push(
      `配置不一致：SHARED_CONFIG.${section}.${tsKey}=${tsValue ?? '(缺失)'}，config.rs::${rustName}=${rustValue ?? '(缺失)'}`,
    );
  }
}

// 2. 数据库 URL：contracts/config.ts ↔ config.rs。
const storageBody = tsConstObjectBody(sharedBody, 'storage');
const dbUrl = tsField(storageBody, 'databaseUrl');
const rustDbUrl = rustConst(rustConfigSource, 'DB_URL');
if (dbUrl !== rustDbUrl) {
  errors.push(`DB URL 不一致：contracts=${dbUrl ?? '(缺失)'}，config.rs=${rustDbUrl ?? '(缺失)'}`);
}

// 3. 事件名：contracts/config.ts events ↔ config.rs *_EVENT（EVENTS 必须派生自 SHARED_CONFIG）。
const eventsBody = tsConstObjectBody(sharedBody, 'events');
for (const [rustName, tsKey] of [
  ['STATUS_EVENT', 'status'],
  ['CAST_PROMPT_EVENT', 'castPrompt'],
]) {
  const tsValue = tsField(eventsBody, tsKey);
  const rustValue = rustConst(rustConfigSource, rustName);
  if (tsValue !== rustValue) {
    errors.push(
      `事件名不一致：${rustName}=${rustValue ?? '(缺失)'}，contracts events.${tsKey}=${tsValue ?? '(缺失)'}`,
    );
  }
}
if (!contractsIndexSource.includes('SHARED_CONFIG.events')) {
  errors.push('contracts/index.ts 的 EVENTS 必须由 SHARED_CONFIG.events 派生，禁止重复字面量');
}

// 4. 应用元数据：contracts/config.ts ↔ Cargo.toml ↔ tauri.conf.json。
const versionAt = cargoManifest.indexOf('version = "');
const versionPrefix = 'version = "';
const cargoVersion =
  versionAt < 0
    ? null
    : cargoManifest.slice(
        versionAt + versionPrefix.length,
        cargoManifest.indexOf('"', versionAt + versionPrefix.length),
      );
const appBody = tsConstObjectBody(sharedBody, 'app');
const metadataPairs = [
  ['version', tsField(appBody, 'version'), cargoVersion, tauriConf.version],
  [
    'name',
    tsField(appBody, 'name'),
    rustConst(rustConfigSource, 'APP_NAME'),
    tauriConf.productName,
  ],
  ['identifier', tsField(appBody, 'identifier'), null, tauriConf.identifier],
];
for (const [label, tsValue, rustValue, confValue] of metadataPairs) {
  const editionValue =
    label === 'name' ? `${tsValue} Lite` : label === 'identifier' ? `${tsValue}.lite` : null;
  if (
    tsValue == null ||
    (rustValue != null && rustValue !== tsValue) ||
    (confValue != null && confValue !== tsValue && confValue !== editionValue)
  ) {
    errors.push(
      `应用元数据不一致 ${label}：contracts=${tsValue ?? '?'}，Rust=${rustValue ?? '-'}，tauri.conf=${confValue ?? '?'}`,
    );
  }
}
if (packageManifest.version !== tsField(appBody, 'version')) {
  errors.push(
    `package.json 版本不一致：package=${packageManifest.version ?? '?'}，contracts=${tsField(appBody, 'version') ?? '?'}`,
  );
}

const canonicalName = tsField(appBody, 'name');
const canonicalIdentifier = tsField(appBody, 'identifier');
// 基础 tauri.conf.json 是 Lite 身份；完整版通过 --config 深合并必须显式覆盖回正式身份，
// 否则会继承 Lite 的 productName/identifier，与 Lite 共用应用数据目录。省略是错误而非合法继承。
const fullOverrides = [
  ['productName', canonicalName],
  ['identifier', canonicalIdentifier],
];
for (const [field, canonical] of fullOverrides) {
  // 完整版配置必须显式声明正式身份，而不是依赖深合并后的结果。
  const declared = fullTauriConf[field];
  if (declared !== canonical) {
    errors.push(
      `完整版元数据不一致：tauri.full.conf.json.${field}=${declared ?? '省略'}，应为 ${canonical ?? '?'}；基础配置是 Lite 身份，完整版必须显式覆盖`,
    );
  }
}

// updater 端点必须与 edition 对齐，否则 Lite 可能下载完整版清单（或反向）。
const liteEndpoints = tauriConf.plugins?.updater?.endpoints ?? [];
const fullEndpoints = fullTauriConf.plugins?.updater?.endpoints ?? [];
if (!liteEndpoints.some((url) => url.endsWith('/latest-lite.json'))) {
  errors.push('Lite updater endpoint 必须以 /latest-lite.json 结尾');
}
if (liteEndpoints.some((url) => url.endsWith('/latest.json'))) {
  errors.push('Lite updater endpoint 不能指向 /latest.json');
}
if (!fullEndpoints.some((url) => url.endsWith('/latest.json'))) {
  errors.push('完整版 updater endpoint 必须以 /latest.json 结尾');
}
if (!tauriConf.plugins?.updater?.pubkey) {
  errors.push('tauri.conf.json 缺少 updater pubkey');
}

// 5. 播放器错误码：contracts/player.ts ↔ error.rs serde tag。
const tsCodes = tsArray(playerContractSource, 'PLAYER_ERROR_CODES');
const rustCodes = rustEnumVariants(rustErrorSource, 'PlayerError').map(toSnake);
if (tsCodes.length !== rustCodes.length || tsCodes.some((code, i) => code !== rustCodes[i])) {
  errors.push(
    `PlayerErrorCode 不一致：contracts=[${tsCodes.join(',')}]，error.rs serde=[${rustCodes.join(',')}]`,
  );
}

// 6. 播放器传输方式：contracts/player.ts ↔ domain/player.rs。
const tsTransports = tsArray(playerContractSource, 'PLAYER_TRANSPORTS');
const rustTransports = rustEnumVariants(rustPlayerSource, 'PlayerTransport').map(toSnake);
if (
  tsTransports.length !== rustTransports.length ||
  tsTransports.some((t, i) => t !== rustTransports[i])
) {
  errors.push(
    `PlayerTransport 不一致：contracts=[${tsTransports.join(',')}]，player.rs=[${rustTransports.join(',')}]`,
  );
}

// 7. 契约版本：contracts/index.ts ↔ config.rs PLUGIN_API_VERSION。
const cvAt = contractsIndexSource.indexOf('CONTRACT_VERSION =');
const contractVersion =
  cvAt < 0
    ? null
    : firstDigits(contractsIndexSource.slice(cvAt + 'CONTRACT_VERSION ='.length).trim());
const pluginApiVersion = rustConst(rustConfigSource, 'PLUGIN_API_VERSION');
if (contractVersion !== pluginApiVersion) {
  errors.push(
    `契约版本不一致：CONTRACT_VERSION=${contractVersion ?? '?'}，PLUGIN_API_VERSION=${pluginApiVersion ?? '?'}`,
  );
}

// 8. 快捷键别名表：contracts/shortcut.ts ↔ domain/shortcut.rs。
const tsAliases = pairsFromBody(
  tsConstObjectBody(shortcutContractSource, 'SHORTCUT_MODIFIER_ALIASES'),
);
const rustModAt = rustShortcutSource.indexOf('const MODIFIERS:');
let rustModTail = '';
if (rustModAt >= 0) {
  const rustModEq = rustShortcutSource.indexOf('=', rustModAt);
  const rustModOpen = rustModEq < 0 ? -1 : rustShortcutSource.indexOf('[', rustModEq);
  const rustModEnd = rustModOpen < 0 ? -1 : balancedEnd(rustShortcutSource, rustModOpen);
  rustModTail = rustModEnd < 0 ? '' : rustShortcutSource.slice(rustModOpen, rustModEnd + 1);
}
const rustAliases = pairsFromRustTuples(rustModTail);
for (const [key, value] of tsAliases) {
  if (rustAliases.get(key) !== value) {
    errors.push(
      `快捷键别名不一致 ${key}：contracts=${value}，Rust=${rustAliases.get(key) ?? '(缺失)'}`,
    );
  }
}
for (const [key, value] of rustAliases) {
  if (tsAliases.get(key) !== value) {
    errors.push(
      `快捷键别名不一致 ${key}：Rust=${value}，contracts=${tsAliases.get(key) ?? '(缺失)'}`,
    );
  }
}

// 9. 快捷键命名键：contracts/shortcut.ts 的每个键必须出现在 Rust named match 中。
const tsNamed = pairsFromBody(tsConstObjectBody(shortcutContractSource, 'SHORTCUT_NAMED_KEYS'));
const namedAt = rustShortcutSource.indexOf('let named = match upper {');
let rustNamedText = '';
if (namedAt >= 0) {
  const namedOpen = rustShortcutSource.indexOf('{', namedAt);
  const namedEnd = balancedEnd(rustShortcutSource, namedOpen);
  rustNamedText = namedEnd < 0 ? '' : rustShortcutSource.slice(namedOpen, namedEnd + 1);
}
for (const [key] of tsNamed) {
  if (!rustNamedText.includes('"' + key + '"')) {
    errors.push(`快捷键命名键 ${key} 在 Rust named match 中缺失`);
  }
}

// 10. 接收页路由：contracts/config.ts receiver ↔ config.rs 常量（或 receiver.rs 字面量）。
const receiverBody = tsConstObjectBody(sharedBody, 'receiver');
for (const [key, rustConstName] of [
  ['page', 'RECEIVER_PAGE_PATH'],
  ['status', 'API_STATUS_PATH'],
  ['transport', 'API_TRANSPORT_PATH'],
  ['progress', 'API_PROGRESS_PATH'],
]) {
  const value = tsField(receiverBody, key);
  if (!value) continue;
  const rustValue = rustConst(rustConfigSource, rustConstName);
  if (rustValue != null) {
    if (rustValue !== value) {
      errors.push(
        `接收页路由不一致：contracts.${key}=${value}，config.rs::${rustConstName}=${rustValue}`,
      );
    }
  } else if (!receiverImplSource.includes('"' + value + '"')) {
    // 兼容尚未提升到 config.rs 的中间态：字面量仍在 receiver.rs 里。
    errors.push(`接收页路由 ${value} 既不在 config.rs::${rustConstName}，也不在 dlna/receiver.rs`);
  }
}

// 11. 播放器 adapter id：contracts/player.ts ↔ config.rs。
const builtinBody = tsConstObjectBody(playerContractSource, 'BUILTIN_ADAPTER_IDS');
for (const [tsKey, rustConstName] of [
  ['mpv', 'BUILTIN_MPV_ADAPTER_ID'],
  ['browser', 'BUILTIN_BROWSER_ADAPTER_ID'],
]) {
  const tsValue = tsField(builtinBody, tsKey);
  const rustValue = rustConst(rustConfigSource, rustConstName);
  if (!tsValue || rustValue == null) continue;
  if (tsValue !== rustValue) {
    errors.push(
      `adapter id 不一致：contracts.${tsKey}=${tsValue}，config.rs::${rustConstName}=${rustValue}`,
    );
  }
}
const tsPluginPrefix = tsStringConst(playerContractSource, 'PLUGIN_ADAPTER_PREFIX');
const rustPluginPrefix = rustConst(rustConfigSource, 'PLUGIN_ADAPTER_PREFIX');
if (tsPluginPrefix != null && rustPluginPrefix != null && tsPluginPrefix !== rustPluginPrefix) {
  errors.push(
    `插件 adapter 前缀不一致：contracts=${tsPluginPrefix}，config.rs=${rustPluginPrefix}`,
  );
}

if (errors.length > 0) {
  for (const error of errors) console.error(error);
  console.error(`跨语言契约检查失败：${errors.length} 个问题`);
  process.exit(1);
}

console.log('cross-language contract check passed');
