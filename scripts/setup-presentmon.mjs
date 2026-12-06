import { createHash } from 'node:crypto';
import { mkdir, readFile, writeFile } from 'node:fs/promises';

const folder = new URL('../.runtime/presentmon/', import.meta.url);
const destination = new URL('PresentMon.exe', folder);
const digest = 'd74183e7ae630f72cd3690be0373ecbfdc6cbb86578148aab8fa2a7166068f34';
const verified = bytes => bytes.length === 927304 && createHash('sha256').update(bytes).digest('hex') === digest;
let bytes = await readFile(destination).catch(error => {
  if (error.code === 'ENOENT') return null;
  throw error;
});
if (!bytes || !verified(bytes)) {
  const base = 'https://github.com/GameTechDev/PresentMon/releases/download/v2.4.1/';
  const response = await fetch(new URL('PresentMon-2.4.1-x64.exe', base), { signal: AbortSignal.timeout(30_000) });
  if (!response.ok) throw Error(`PresentMon download failed (HTTP ${response.status})`);
  bytes = Buffer.from(await response.arrayBuffer());
  if (!verified(bytes)) throw Error('PresentMon release checksum mismatch');
  await mkdir(folder, { recursive: true });
  await writeFile(destination, bytes);
}
