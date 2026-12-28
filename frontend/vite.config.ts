import react from '@vitejs/plugin-react'
import { defineConfig, loadEnv } from 'vite'
import { compact } from './compact'

// `npm run dev` shows changes at once and sends everything else to a backend that was started
// with `HARNEX_DEV_ORIGIN=http://localhost:5173 harnex --port 4870`.
const backend = loadEnv('', '.', 'HARNEX_').HARNEX_BACKEND ?? 'http://127.0.0.1:4870'

export default defineConfig(({ mode }) => ({
  base: './',
  plugins: [react()],
  css: { postcss: { plugins: [compact()] } },
  server: { proxy: { '/api': { target: backend, ws: true, changeOrigin: true } } },
  // The sample is one file. The app itself loads its pages when they are needed.
  build: { target: 'es2023', assetsInlineLimit: 0, chunkSizeWarningLimit: 900, rollupOptions: { output: { inlineDynamicImports: mode === 'sample' } } },
}))
