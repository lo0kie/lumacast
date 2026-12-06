/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_LUMACAST_EDITION?: 'full' | 'lite';
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
