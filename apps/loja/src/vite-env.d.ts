/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Shared Rust API URL, injected in the store's deployment build. */
  readonly VITE_API_URL?: string;
  readonly VITE_CAPACITOR_APP?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
