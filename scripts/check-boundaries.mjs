// 分层边界检查：不引入额外依赖，扫描 import / use 说明符。
// 规则与 docs/ARCHITECTURE.md 的依赖方向一致；发现越界时 exit 1。
//
// 同时检查前端（src/）与 Rust（src-tauri/src/），避免分层规则只靠人读。
import { readdir, readFile } from 'node:fs/promises';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const rootPath = fileURLToPath(new URL('../src/', import.meta.url));

/**
 * 每层的禁止依赖。
 * `contracts` 是前后端共享的纯类型模块，可被任何层引用，因此不设限制。
 * `receiver` 是独立页面，只能碰共享契约，不能碰桌面端的应用层与基础设施。
 */
const rules = {
  domain: [
    ['@/application', 'domain 不能依赖 application'],
    ['@/infrastructure', 'domain 不能依赖 infrastructure'],
    ['@/interfaces', 'domain 不能依赖 interfaces'],
    ['@/composition', 'domain 不能依赖 composition'],
    ['@/receiver', 'domain 不能依赖接收页'],
    ['@tauri-apps', 'domain 不能依赖 Tauri'],
  ],
  application: [
    ['@/infrastructure', 'application 不能依赖 infrastructure'],
    ['@/interfaces', 'application 不能依赖 interfaces'],
    ['@/composition', 'application 不能依赖 composition'],
    ['@/receiver', 'application 不能依赖接收页'],
    ['@tauri-apps', 'application 不能依赖 Tauri'],
  ],
  infrastructure: [
    ['@/interfaces', 'infrastructure 不能依赖 interfaces'],
    ['@/composition', 'infrastructure 不能依赖 composition'],
  ],
  interfaces: [
    ['@/infrastructure', 'interfaces 只能通过 application 端口访问外部实现'],
    ['@/composition', 'interfaces 不应直接引用组合根，应由入口注入'],
    ['@tauri-apps', 'interfaces 不应直接调用 Tauri，应通过 application 端口'],
  ],
  receiver: [
    ['@/application', '接收页不能依赖桌面端应用层'],
    ['@/infrastructure', '接收页不能依赖 infrastructure'],
    ['@/interfaces', '接收页不能依赖 interfaces'],
    ['@/composition', '接收页不能依赖组合根'],
    ['@/domain', '接收页不能依赖桌面端领域模型'],
    ['@tauri-apps', '接收页是普通网页，不能依赖 Tauri'],
  ],
  shared: [
    ['@/application', 'shared 只放无业务依赖的纯工具'],
    ['@/composition', 'shared 不能依赖组合根'],
    ['@/config', 'shared 不能依赖运行时配置'],
    ['@/contracts', 'shared 不能依赖业务契约'],
    ['@/domain', 'shared 不能依赖领域模型'],
    ['@/infrastructure', 'shared 不能依赖 infrastructure'],
    ['@/interfaces', 'shared 不能依赖表现层'],
    ['@/receiver', 'shared 不能依赖接收页'],
    ['@tauri-apps', 'shared 不能依赖 Tauri'],
  ],
  // 组合根可以有意识地同时依赖 application 与 infrastructure；
  // 它不能反过来被别人引用，所以只禁止依赖表现层。
  composition: [['@/interfaces', 'composition 不应依赖 interfaces，应由入口调用']],
};

const files = [];
async function collect(dir, keep) {
  const found = [];
  await walk(dir, keep, found);
  return found;
}

async function walk(dir, keep, out) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) await walk(path, keep, out);
    else if (keep(entry.name)) out.push(path);
  }
}

files.push(...(await collect(rootPath, (name) => /\.(ts|tsx)$/.test(name))));

let failed = false;
for (const file of files) {
  const rel = relative(rootPath, file).replaceAll('\\', '/');
  const layer = rel.split('/')[0];
  const forbidden = rules[layer];
  if (!forbidden) continue;

  const source = await readFile(file, 'utf8');
  // 覆盖 `from 'x'`、`import('x')` 与副作用 `import 'x'`。
  for (const match of source.matchAll(/(?:from\s+|import\s*\(?\s*)["']([^"']+)["']/g)) {
    const spec = match[1];
    const hit = forbidden.find(([prefix]) => spec === prefix || spec.startsWith(`${prefix}/`));
    if (hit) {
      failed = true;
      console.error(`src/${rel}: 禁止导入 ${spec} —— ${hit[1]}`);
    }
  }
}

// Rust 侧同样检查 crate:: 路径。
const rustRoot = fileURLToPath(new URL('../src-tauri/src/', import.meta.url));
const rustRules = {
  domain: ['crate::application', 'crate::infrastructure', 'crate::interfaces'],
  application: ['crate::infrastructure', 'crate::interfaces'],
  infrastructure: ['crate::interfaces'],
};
const rustFiles = await collect(rustRoot, (name) => name.endsWith('.rs'));

for (const file of rustFiles) {
  const rel = relative(rustRoot, file).replaceAll('\\', '/');
  const layer = rel.split('/')[0];
  const forbidden = rustRules[layer];
  if (!forbidden) continue;

  const source = await readFile(file, 'utf8');
  // 测试模块允许使用替身实现，切掉 `#[cfg(test)]` 之后的内容再检查。
  const testIndex = source.indexOf('#[cfg(test)]');
  const production = testIndex === -1 ? source : source.slice(0, testIndex);

  // Flatten grouped imports (`use crate::{application::Foo}`) and scan the
  // whole production body so inline paths are covered too. Comments are
  // removed first to avoid flagging documentation examples.
  const withoutComments = production.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/\/\/[^\n]*/g, ' ');
  const normalized = withoutComments.replace(/crate::\{/g, 'crate::').replace(/[{}]/g, ' ');
  const hit = forbidden.find((prefix) => {
    if (normalized.includes(prefix)) return true;
    // `crate::{config, application::Foo}` does not contain the literal
    // `crate::application`; inspect the first brace level as well.
    const short = prefix.slice('crate::'.length);
    return new RegExp(`crate::\\{[^}]*\\b${short}::`).test(withoutComments);
  });
  if (hit) {
    failed = true;
    console.error(`src-tauri/src/${rel}: 禁止 ${hit}`);
  }
}

if (failed) {
  process.exitCode = 1;
} else {
  console.log(`boundary check passed (${files.length} ts/tsx, ${rustFiles.length} rs)`);
}
