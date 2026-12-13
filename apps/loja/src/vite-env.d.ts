/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Shared Rust API URL, injected in the store's deployment build. */
  readonly VITE_API_URL?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
