import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Configuración de Vite pensada para Tauri: puerto fijo, sin limpiar la
// consola (así se ven los errores de Rust) y variables de entorno Tauri.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
    watch: {
      ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**', '**/dist/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_'],
  build: {
    target: ['es2022', 'chrome105', 'safari15'],
    sourcemap: false,
    chunkSizeWarningLimit: 1400,
  },
});
