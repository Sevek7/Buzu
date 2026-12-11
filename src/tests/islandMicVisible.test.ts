import {expect, it} from 'vitest';
import shell from '../desktop/IslandShell.vue?raw';

// The microphone must never listen unseen: the wake-word mic shows whenever the
// listener runs, in every compact mode, media included.
it('never hides the listening mic on the compact island', async () => {
  // Vitest strips CSS imports, so read the stylesheet itself (no Node types here).
  const fsModule: string = 'node:fs';
  const {readFileSync} = await import(fsModule) as {readFileSync(path: URL, encoding: 'utf8'): string};
  const css = readFileSync(new URL('../desktop/island.css', import.meta.url), 'utf8');
  expect(css).not.toMatch(/compact-wake\s*\{[^}]*display\s*:\s*none/);
  expect(css).toMatch(/\[data-compact="media"\]:has\(\.compact-wake\)/);
  expect(shell).toMatch(/v-if="wakeListening&&!privacy" class="compact-wake"/);
});
