import type { Locale } from '@/domain/locale';

import type zhCN from './locales/zh-CN.json';

export type Messages = typeof zhCN;
export type { Locale };

type Primitive = string | number | boolean | null;

export type DotPaths<T, Prefix extends string = ''> = {
  [K in keyof T & string]: T[K] extends Primitive
    ? `${Prefix}${K}`
    : `${Prefix}${K}.${DotPaths<T[K]>}`;
}[keyof T & string];

export type TranslationKey = DotPaths<Messages>;
