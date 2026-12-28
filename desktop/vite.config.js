import { defineConfig } from 'vite';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));

export default defineConfig({
  root: resolve(here, '../web'),
  server: { port: 1420, strictPort: true },
  build: {
    outDir: resolve(here, 'dist'),
    emptyOutDir: true,
  },
});
