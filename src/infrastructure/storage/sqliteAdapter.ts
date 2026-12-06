import Database from '@tauri-apps/plugin-sql';

import type { StoragePort } from '@/application/ports';
import { STORAGE } from '@/config/storage';
import { createLogger } from '@/shared/logger';

import { parseJson } from './json';

interface KvRow {
  value: string;
}

const log = createLogger('storage/sqlite');

export class SqliteStorageAdapter implements StoragePort {
  private readonly database: Promise<Database>;

  constructor() {
    this.database = Database.load(STORAGE.databaseUrl).then(async (db) => {
      await db.execute(
        `CREATE TABLE IF NOT EXISTS ${STORAGE.table} (
          key TEXT PRIMARY KEY NOT NULL,
          value TEXT NOT NULL,
          updated_at TEXT NOT NULL
        )`,
      );
      return db;
    });
  }

  async get<T>(key: string): Promise<T | null> {
    const db = await this.database;
    const rows = await db.select<KvRow[]>(`SELECT value FROM ${STORAGE.table} WHERE key = $1`, [
      key,
    ]);
    const row = rows[0];
    return row ? parseJson<T>(row.value, key, log) : null;
  }

  async set<T>(key: string, value: T): Promise<void> {
    const db = await this.database;
    await db.execute(
      `INSERT INTO ${STORAGE.table} (key, value, updated_at)
       VALUES ($1, $2, $3)
       ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at`,
      [key, JSON.stringify(value), new Date().toISOString()],
    );
  }

  async remove(key: string): Promise<void> {
    const db = await this.database;
    await db.execute(`DELETE FROM ${STORAGE.table} WHERE key = $1`, [key]);
  }
}
