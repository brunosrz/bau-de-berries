/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_CAPACITOR_APP?: string;
  readonly VITE_API_URL?: string;
  readonly VITE_GOOGLE_SITE_VERIFICATION?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
