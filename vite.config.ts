import { defineConfig, type Plugin } from 'vite';
import vue from '@vitejs/plugin-vue';
import { notesFor, parseChangelog } from './src/desktop/whatsNew';

/** Bundles only this version's CHANGELOG.md section, parsed at build time. */
function releaseNotes(): Plugin {
  const id = 'virtual:buzu-release-notes', resolved = '\0' + id;
  const changelog = new URL('./CHANGELOG.md', import.meta.url), pkg = new URL('./package.json', import.meta.url);
  // Untyped on purpose: the project has no Node type package.
  const fsModule: string = 'node:fs';
  return {
    name: 'buzu-release-notes',
    resolveId: source => (source === id ? resolved : undefined),
    async load(source) {
      if (source !== resolved) return;
      const { readFileSync } = await import(fsModule) as { readFileSync(path: URL, encoding: 'utf8'): string };
      this.addWatchFile(decodeURIComponent(changelog.pathname.replace(/^\/([A-Za-z]:)/, '$1')));
      const version = String(JSON.parse(readFileSync(pkg, 'utf8')).version);
      const notes = notesFor(parseChangelog(readFileSync(changelog, 'utf8')), version);
      return `export const appVersion=${JSON.stringify(version)};export const releaseNotes=${JSON.stringify(notes)};`;
    },
  };
}
export default defineConfig({ plugins: [vue(), releaseNotes()], server: { port: 5186, strictPort: true, watch: { ignored: ['**/src-tauri/**','**/docs/sound-lab/**','**/docs/flame-character/**', '**/checkpoints/**'] } }, build: { target: 'es2022',
  // The CSP allows fonts from 'self' only, so never inline a font as a data: URL
  // (a small KaTeX font was inlined and blocked).
  assetsInlineLimit: (file: string) => (/\.(woff2?|ttf|otf)$/.test(file) ? false : undefined),rollupOptions:{input:{studio:'index.html',desktop:'desktop.html',dashboard:'dashboard.html',laser:'laser.html',dock:'dock.html',snip:'snip.html'}} } });
