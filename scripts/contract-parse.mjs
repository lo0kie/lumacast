// 契约检查共用的源码解析工具：括号配对、常量提取、枚举变体、Map 转换。
// 这些函数只做文本解析，不含任何项目特定规则，因此 check-commands.mjs 与
// check-contracts.mjs 可以共用同一份实现。

import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';

/** Tauri 自行注入、前端不需要传的参数类型 */
const INJECTED_PARAM = /^(?:tauri::)?(?:State|AppHandle|Window|WebviewWindow|Webview|Request)\b/;

/**
 * 递归收集目录下符合条件的文件。
 * @param {string} dir 起始目录
 * @param {(name: string) => boolean} keep 文件过滤条件
 * @returns {Promise<string[]>} 匹配的绝对路径列表
 */
async function walk(dir, keep) {
  const files = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) files.push(...(await walk(path, keep)));
    else if (keep(entry.name)) files.push(path);
  }
  return files;
}

/**
 * 按顶层逗号切分 Rust 参数列表；只跟踪括号深度，不把生命周期撇号当字符串。
 * @param {string} text 参数列表文本
 * @returns {string[]} 各参数片段
 */
function splitRustParams(text) {
  const parts = [];
  let start = 0;
  let depth = 0;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (char === '(' || char === '<' || char === '[') depth += 1;
    else if (char === ')' || char === '>' || char === ']') depth -= 1;
    else if (char === ',' && depth === 0) {
      parts.push(text.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((part) => part.trim()).filter(Boolean);
}

/**
 * 找到与指定左括号匹配的右括号位置，跳过字符串与转义。
 * @param {string} text 待扫描文本
 * @param {number} openIndex 左括号下标
 * @param {string} openChar 左括号字符
 * @param {string} closeChar 右括号字符
 * @returns {number} 匹配的右括号下标，找不到时为 -1
 */
function findClosing(text, openIndex, openChar, closeChar) {
  let depth = 0;
  let quote = null;
  for (let index = openIndex; index < text.length; index += 1) {
    const char = text[index];
    if (quote) {
      if (char === '\\') index += 1;
      else if (char === quote) quote = null;
      continue;
    }
    if (char === "'" || char === '"' || char === '`') quote = char;
    else if (char === openChar) depth += 1;
    else if (char === closeChar) {
      depth -= 1;
      if (depth === 0) return index;
    }
  }
  return -1;
}

/**
 * 找到 Rust 函数参数列表的右括号；类型中的泛型尖括号也计入深度。
 * @param {string} text Rust 源码
 * @param {number} openIndex 参数列表左括号下标
 * @returns {number} 匹配的右括号下标，找不到时为 -1
 */
function findRustClosing(text, openIndex) {
  let depth = 0;
  for (let index = openIndex; index < text.length; index += 1) {
    const char = text[index];
    if (char === '(' || char === '<' || char === '[') depth += 1;
    else if (char === ')' || char === '>' || char === ']') {
      depth -= 1;
      if (char === ')' && depth === 0) return index;
    }
  }
  return -1;
}

/**
 * 把 snake_case 参数名转成 Tauri 前端使用的 camelCase。
 * @param {string} name Rust 参数名
 * @returns {string} camelCase 参数名
 */
function toCamelCase(name) {
  return name.replace(/_([a-z0-9])/g, (_, char) => char.toUpperCase());
}

/**
 * 扫描 Rust 源码，收集所有 #[tauri::command] 的参数契约。
 * @param {string} rustRoot Rust 源码根目录
 * @returns {Promise<Map<string, { required: Set<string>, optional: Set<string> }>>} 命令名到参数集合
 */
async function collectRustCommands(rustRoot) {
  const files = await walk(rustRoot, (name) => name.endsWith('.rs'));
  const commands = new Map();
  const commandPattern =
    /#\[tauri::command(?:\s*\([^\]]*\))?\]\s*pub\s+(?:async\s+)?fn\s+([a-z0-9_]+)\s*\(/g;
  for (const file of files) {
    const source = await readFile(file, 'utf8');
    for (const match of source.matchAll(commandPattern)) {
      const name = match[1];
      const openIndex = match.index + match[0].length - 1;
      const closeIndex = findRustClosing(source, openIndex);
      if (closeIndex === -1) continue;
      const required = new Set();
      const optional = new Set();
      for (const param of splitRustParams(source.slice(openIndex + 1, closeIndex))) {
        const colon = param.indexOf(':');
        if (colon === -1) continue;
        const paramName = param
          .slice(0, colon)
          .trim()
          .replace(/^mut\s+/, '');
        const paramType = param.slice(colon + 1).trim();
        if (!paramName || INJECTED_PARAM.test(paramType)) continue;
        const isOptional = /^(?:Option\s*<|(?:(?:core|std)::)?option::Option\s*<)/.test(paramType);
        (isOptional ? optional : required).add(toCamelCase(paramName));
      }
      commands.set(name, { required, optional });
    }
  }
  return commands;
}

/**
 * 从 lib.rs 的 generate_handler![...] 读取已注册命令。
 * @param {string} rustRoot Rust 源码根目录
 * @returns {Promise<Set<string>>} 已注册命令名集合
 */
async function collectRegisteredCommands(rustRoot) {
  const source = await readFile(join(rustRoot, 'lib.rs'), 'utf8');
  const block = source.match(/generate_handler!\[([\s\S]*?)\]\)/);
  if (!block) return new Set();
  return new Set(
    block[1]
      .split(',')
      .map((item) => item.trim().split('::').pop())
      .filter((name) => /^[a-z0-9_]+$/.test(name)),
  );
}

/**
 * 按顶层逗号切分 TS 文本，正确跳过字符串、函数调用与嵌套结构。
 * @param {string} text 待切分文本
 * @returns {string[]} 顶层片段
 */
function splitTopLevel(text) {
  const parts = [];
  let start = 0;
  let depth = 0;
  let quote = null;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (quote) {
      if (char === '\\') index += 1;
      else if (char === quote) quote = null;
      continue;
    }
    if (char === "'" || char === '"' || char === '`') quote = char;
    else if (char === '(' || char === '[' || char === '{') depth += 1;
    else if (char === ')' || char === ']' || char === '}') depth -= 1;
    else if (char === ',' && depth === 0) {
      parts.push(text.slice(start, index));
      start = index + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((part) => part.trim()).filter(Boolean);
}

/**
 * 解析 invoke 调用的第二个参数对象字面量，提取属性名。
 * @param {string} args invoke 括号内的完整参数文本
 * @param {string} literal 已匹配的命令字符串字面量
 * @returns {{ keys: Set<string>, dynamic: boolean }} 属性名集合与是否含动态写法
 */
function parseInvokeArgs(args, literal) {
  const literalIndex = args.indexOf(literal);
  const afterLiteral = args.slice(literalIndex + literal.length).trim();
  if (!afterLiteral.startsWith(',')) return { keys: new Set(), dynamic: false };
  const rest = afterLiteral.slice(1).trim();
  if (!rest.startsWith('{')) return { keys: new Set(), dynamic: true };
  const closeIndex = findClosing(rest, 0, '{', '}');
  if (closeIndex === -1) return { keys: new Set(), dynamic: true };
  const inner = rest.slice(1, closeIndex);
  const keys = new Set();
  let dynamic = false;
  for (const property of splitTopLevel(inner)) {
    if (property.startsWith('...')) {
      dynamic = true;
      continue;
    }
    const keyMatch = property.match(/^([A-Za-z_$][\w$]*)\s*(?::|$)/);
    if (keyMatch) keys.add(keyMatch[1]);
    else dynamic = true;
  }
  return { keys, dynamic };
}

const BACKSLASH = String.fromCharCode(92);

/** 找配对右括号，跳过字符串与转义。 */
function balancedEnd(text, open) {
  const close = { '{': '}', '[': ']', '(': ')' }[text[open]];
  if (!close) return -1;
  let depth = 0;
  let quote = null;
  for (let i = open; i < text.length; i += 1) {
    const c = text[i];
    if (quote) {
      if (c === BACKSLASH) {
        i += 1;
        continue;
      }
      if (c === quote) quote = null;
      continue;
    }
    if (c === "'" || c === '"' || c === '`') quote = c;
    else if (c === '{' || c === '[' || c === '(') depth += 1;
    else if (c === '}' || c === ']' || c === ')') {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** 取 `export const NAME ... { ... }` 的对象体。 */
function tsConstObjectBody(source, name) {
  const at = source.indexOf(name);
  if (at < 0) return null;
  const open = source.indexOf('{', at);
  if (open < 0) return null;
  const end = balancedEnd(source, open);
  return end < 0 ? null : source.slice(open + 1, end);
}

/** 从对象体取 `key: 'value'` 或 `key: number`。 */
function tsField(body, key) {
  if (!body) return null;
  const at = body.indexOf(key + ': ');
  if (at < 0) return null;
  let value = body.slice(at + key.length + 2).trimStart();
  const comma = value.indexOf(',');
  if (comma >= 0) value = value.slice(0, comma);
  value = value.trim();
  if (value.startsWith("'") && value.endsWith("'")) return value.slice(1, -1);
  return value;
}

/** 取 `pub const NAME: T = value;` 的值（去引号与数字下划线）。 */
function rustConst(source, name) {
  const marker = 'pub const ' + name + ':';
  const at = source.indexOf(marker);
  if (at < 0) return null;
  const eq = source.indexOf('=', at + marker.length);
  const semi = source.indexOf(';', eq);
  if (eq < 0 || semi < 0) return null;
  let value = source.slice(eq + 1, semi).trim();
  if (value.startsWith('"') && value.endsWith('"')) return value.slice(1, -1);
  return value.replaceAll('_', '');
}

/** 取 `export const NAME = 'value'` 的顶层字符串常量。 */
function tsStringConst(source, name) {
  const marker = 'export const ' + name + " = '";
  const at = source.indexOf(marker);
  if (at < 0) return null;
  const start = at + marker.length;
  const end = source.indexOf("'", start);
  if (end < 0) return null;
  return source.slice(start, end);
}

/** 取 `export const NAME = ['a', 'b']` 的字符串数组。 */
function tsArray(source, name) {
  const at = source.indexOf('export const ' + name);
  if (at < 0) return [];
  const open = source.indexOf('[', at);
  if (open < 0) return [];
  const end = balancedEnd(source, open);
  if (end < 0) return [];
  const out = [];
  let i = open + 1;
  while (i < end) {
    const q = source.indexOf("'", i);
    if (q < 0 || q >= end) break;
    const q2 = source.indexOf("'", q + 1);
    if (q2 < 0 || q2 >= end) break;
    out.push(source.slice(q + 1, q2));
    i = q2 + 1;
  }
  return out;
}

/** 取 `pub enum NAME { A, B }` 的变体名。 */
function rustEnumVariants(source, name) {
  const marker = 'pub enum ' + name + ' {';
  const at = source.indexOf(marker);
  if (at < 0) return [];
  const open = source.indexOf('{', at);
  if (open < 0) return [];
  const end = balancedEnd(source, open);
  if (end < 0) return [];
  const out = [];
  for (const line of source.slice(open + 1, end).split('\n')) {
    const t = line.trim();
    if (!t || t[0] === '#' || t[0] === '/') continue;
    let i = 0;
    while (i < t.length && /[A-Za-z0-9_]/.test(t[i])) i += 1;
    const token = t.slice(0, i);
    if (token && token[0] >= 'A' && token[0] <= 'Z') out.push(token);
  }
  return out;
}

function toSnake(name) {
  let out = '';
  for (let i = 0; i < name.length; i += 1) {
    const c = name[i];
    if (c >= 'A' && c <= 'Z') {
      if (i > 0) out += '_';
      out += c.toLowerCase();
    } else out += c;
  }
  return out;
}

/** 从 JS 对象体解析 `KEY: 'value'`  into Map。 */
function pairsFromBody(body) {
  const out = new Map();
  if (!body) return out;
  for (const line of body.split('\n')) {
    const colon = line.indexOf(':');
    const q1 = line.indexOf("'", colon + 1);
    if (colon < 0 || q1 < 0) continue;
    const q2 = line.indexOf("'", q1 + 1);
    if (q2 < 0) continue;
    out.set(line.slice(0, colon).trim(), line.slice(q1 + 1, q2));
  }
  return out;
}

/** 从 Rust `[("K", "V"), ...]` 解析 into Map。 */
function pairsFromRustTuples(body) {
  const out = new Map();
  let i = 0;
  while (true) {
    const o1 = body.indexOf('("', i);
    if (o1 < 0) break;
    const c1 = body.indexOf('"', o1 + 2);
    const o2 = body.indexOf('"', c1 + 1);
    const c2 = body.indexOf('"', o2 + 1);
    if (c1 < 0 || o2 < 0 || c2 < 0) break;
    out.set(body.slice(o1 + 2, c1), body.slice(o2 + 1, c2));
    i = c2 + 1;
  }
  return out;
}

function firstDigits(s) {
  let i = 0;
  while (i < s.length && s[i] >= '0' && s[i] <= '9') i += 1;
  return i === 0 ? null : s.slice(0, i);
}

export {
  walk,
  splitRustParams,
  findClosing,
  findRustClosing,
  toCamelCase,
  collectRustCommands,
  collectRegisteredCommands,
  splitTopLevel,
  parseInvokeArgs,
  tsConstObjectBody,
  tsField,
  rustConst,
  tsStringConst,
  tsArray,
  rustEnumVariants,
  toSnake,
  pairsFromBody,
  pairsFromRustTuples,
  firstDigits,
  balancedEnd,
  INJECTED_PARAM,
};
