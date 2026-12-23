/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Release version from package.json, injected by Vite at build time. */
  readonly VITE_APP_VERSION: string;
}
