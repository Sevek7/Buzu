// Pinned sherpa-onnx v2.0.3 Windows x64 shared libraries (Apache-2.0) for the
// opt-in "Hey Buzu" wake word. The archive and the two runtime DLLs are checked
// against SHA-256 before use; the Rust build links against the same files.
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const folder = join(root, '.runtime', 'sherpa');
const name = 'sherpa-onnx-v2.0.3-win-x64-shared-MT-Release-lib';
export const sherpaLib = join(folder, name, 'lib');
const archive = { size: 8551938, sha256: '61a0b0371b54554c65068f994c83de482e78928fa9d0b7dfb7c35a451595e7fb' };
const files = {
  'sherpa-onnx-c-api.dll': 'db8966222b5304710acc1705665767633afba463d9be327c580e25e71ea603aa',
  'onnxruntime.dll': '7f66f939a881baf4f46a2216496798edf4a1429878b646d12674aa62f27d8a25',
};
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const ready = () => Object.entries(files).every(([file, digest]) => existsSync(join(sherpaLib, file)) && sha(readFileSync(join(sherpaLib, file))) === digest)
  && existsSync(join(sherpaLib, 'sherpa-onnx-c-api.lib')) && existsSync(join(sherpaLib, 'onnxruntime.lib'));

export async function setupSherpa() {
  if (process.platform !== 'win32' || ready()) return sherpaLib;
  const url = `https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.3/${name}.tar.bz2`;
  const response = await fetch(url, { signal: AbortSignal.timeout(120_000) });
  if (!response.ok) throw Error(`sherpa-onnx download failed (HTTP ${response.status})`);
  const bytes = Buffer.from(await response.arrayBuffer());
  if (bytes.length !== archive.size || sha(bytes) !== archive.sha256) throw Error('sherpa-onnx release checksum mismatch');
  mkdirSync(folder, { recursive: true });
  rmSync(join(folder, name), { recursive: true, force: true });
  const path = join(folder, `${name}.tar.bz2`);
  writeFileSync(path, bytes);
  // Windows' own bsdtar extracts .tar.bz2.
  const tar = join(process.env.SystemRoot ?? 'C:/Windows', 'System32', 'tar.exe');
  const result = spawnSync(tar, ['-xjf', path, '-C', folder], { windowsHide: true, stdio: 'inherit' });
  rmSync(path, { force: true });
  if (result.status !== 0) throw Error('Cannot extract sherpa-onnx libraries');
  if (!ready()) throw Error('sherpa-onnx library checksum mismatch');
  return sherpaLib;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await setupSherpa();
