import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  // `--mode site` builds the website's live demo, which is served from a subfolder.
  base: mode === 'site' ? './' : '/',
  build: { target: 'es2023' },
  // The dev-only browser mock serves images from the local index (outside the project).
  server: { port: 5173, strictPort: true, fs: { strict: false } },
}))
