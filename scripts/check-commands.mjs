// 前后端命令契约检查：扫描 Rust #[tauri::command] 与前端 invoke 字面量调用。
// 捕获命令未注册、必填参数缺失、参数名拼错等问题；出错时 exit 1。
// 跨语言常量/类型镜像的校验见 check-contracts.mjs（由 check:architecture 一起跑）。
import { readFile } from 'node:fs/promises';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  collectRegisteredCommands,
  collectRustCommands,
  findClosing,
  parseInvokeArgs,
  walk,
} from './contract-parse.mjs';

const rootPath = fileURLToPath(new URL('..', import.meta.url));
const rustRoot = join(rootPath, 'src-tauri', 'src');
const frontendRoot = join(rootPath, 'src');

const commands = await collectRustCommands(rustRoot);
const registered = await collectRegisteredCommands(rustRoot);
const files = await walk(frontendRoot, (name) => /\.(ts|tsx)$/.test(name));
const invokePattern = /\binvoke\b\s*(?:<[^()]*>)?\s*\(\s*(['"])([a-z0-9_]+)\1/g;

let callCount = 0;
let skipped = 0;
const errors = [];

for (const file of files) {
  const source = await readFile(file, 'utf8');
  const rel = relative(rootPath, file).replaceAll('\\', '/');
  for (const match of source.matchAll(invokePattern)) {
    callCount += 1;
    const command = match[2];
    const line = source.slice(0, match.index).split('\n').length;
    const openIndex = match.index + match[0].lastIndexOf('(');
    const closeIndex = findClosing(source, openIndex, '(', ')');
    if (closeIndex === -1) {
      errors.push(`${rel}:${line} 无法解析 invoke('${command}') 的参数`);
      continue;
    }
    const literal = `${match[1]}${command}${match[1]}`;
    const { keys, dynamic } = parseInvokeArgs(source.slice(openIndex + 1, closeIndex), literal);
    if (dynamic) {
      skipped += 1;
      continue;
    }

    const contract = commands.get(command);
    if (!contract) {
      errors.push(`${rel}:${line} 调用了不存在的命令 ${command}`);
      continue;
    }
    if (!registered.has(command)) {
      errors.push(`${rel}:${line} 命令 ${command} 未在 generate_handler 中注册`);
    }
    const declared = new Set([...contract.required, ...contract.optional]);
    for (const key of keys) {
      if (!declared.has(key)) errors.push(`${rel}:${line} 命令 ${command} 没有参数 ${key}`);
    }
    for (const param of contract.required) {
      if (!keys.has(param)) errors.push(`${rel}:${line} 命令 ${command} 缺少必填参数 ${param}`);
    }
  }
}

if (errors.length > 0) {
  for (const error of errors) console.error(error);
  console.error(`命令契约检查失败：${errors.length} 个问题`);
  process.exit(1);
}

const skippedNote = skipped > 0 ? `，跳过 ${skipped} 个动态参数调用` : '';
console.log(
  `command contract check passed (${commands.size} commands, ${callCount} invoke calls${skippedNote})`,
);
