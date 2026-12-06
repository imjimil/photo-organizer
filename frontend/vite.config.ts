import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  build: { target: 'es2023' },
  // The dev-only browser mock serves images from the local index (outside the project).
  server: { port: 5173, strictPort: true, fs: { strict: false } },
})
