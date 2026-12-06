import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
export default defineConfig({ plugins: [vue()], server: { port: 5186, strictPort: true, watch: { ignored: ['**/src-tauri/**','**/docs/sound-lab/**','**/docs/flame-character/**', '**/checkpoints/**'] } }, build: { target: 'es2022',rollupOptions:{input:{studio:'index.html',desktop:'desktop.html',dashboard:'dashboard.html',laser:'laser.html',dock:'dock.html'}} } });
