// Project-local build configuration. Uses installed Node/Rust/MSVC; does not
// change machine policy, PATH, registry, security exclusions or global tools.
import {spawn,spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdirSync,writeFileSync,existsSync,readFileSync,readdirSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {setupSherpa} from './setup-sherpa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const work=join(root,'.build'),target=join(root,'src-tauri','target');
const action=process.argv[2]??'setup';
if(!['setup','check','test','build','installer','run'].includes(action))throw Error('Unknown desktop environment action');
mkdirSync(work,{recursive:true});
const env={...process.env,CARGO_TARGET_DIR:target,npm_config_cache:join(work,'npm-cache')};
// Handy's native speech core builds with the existing Visual Studio CMake.
// Keep tool discovery project-local; do not alter the machine's PATH.
if(process.platform==='win32'){
 const cmake=join(process.env.ProgramFiles??'C:/Program Files','Microsoft Visual Studio/18/Community/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin');
 const pathKey=Object.keys(env).find(key=>key.toLowerCase()==='path')??'PATH';
 if(existsSync(join(cmake,'cmake.exe')))env[pathKey]=`${cmake};${env[pathKey]??''}`;
}
env.TRANSCRIBE_CMAKE_ARGS??='-DGGML_NATIVE=OFF';
// The wake-word engine links against pinned, checksum-verified sherpa-onnx DLLs.
if(process.platform==='win32'&&action!=='run')env.SHERPA_ONNX_LIB_DIR=await setupSherpa();
env.CMAKE_BUILD_PARALLEL_LEVEL??='4';
// transcribe-cpp-sys builds through a short junction under %LOCALAPPDATA%	cs.
// This Windows build refuses CMake directory creation through junctions there,
// so builds keep that junction inside the project's ignored .build folder.
if(process.platform==='win32'&&action!=='run')env.LOCALAPPDATA=work;
const npmCli=process.env.npm_execpath??join(dirname(process.execPath),'node_modules','npm','bin','npm-cli.js');
function run(tool,args,{capture=false}={}){
 const result=spawnSync(tool,args,{cwd:root,env,windowsHide:true,encoding:'utf8',stdio:capture?'pipe':'inherit'});
 if(result.error)throw result.error;
 if(result.status!==0)throw Error(`${tool} ${args.join(' ')} failed (${result.status}): ${result.stderr??''}`);
 return result.stdout?.trim();
}
const npm=args=>run(process.execPath,[npmCli,...args]);
const environment={project:root,node:process.version,npm:run(process.execPath,[npmCli,'--version'],{capture:true}),rust:run('rustc',['--version'],{capture:true}),cargo:run('cargo',['--version'],{capture:true}),toolchain:run('rustup',['show','active-toolchain'],{capture:true}),targetDirectory:target,npmCache:env.npm_config_cache,dependencyLocks:['package-lock.json','src-tauri/Cargo.lock'],recordedAtUtc:new Date().toISOString()};
writeFileSync(join(work,'environment.json'),JSON.stringify(environment,null,2)+'\n');
if(action==='setup'){
 run('cargo',['metadata','--locked','--no-deps','--format-version','1','--manifest-path','src-tauri/Cargo.toml'],{capture:true});
 console.log(`Buzu build environment ready: ${work}\n${environment.node} | ${environment.rust}`);
}
if(action==='check'||action==='test'){
 npm(['run','typecheck']);
 run('cargo',['fmt','--manifest-path','src-tauri/Cargo.toml','--check']);
 run('cargo',['check','--locked','--manifest-path','src-tauri/Cargo.toml']);
 // The private experiment build with the wake word compiled in must still compile
 // (the public source leaves that model out, so only when it is present).
 if(existsSync(join(root,'src-tauri','resources','wake','buzu.onnx')))run('cargo',['check','--locked','--features','bundled-wake','--manifest-path','src-tauri/Cargo.toml']);
}
if(action==='test'){
 npm(['test','--','--maxWorkers=2']);
 run('cargo',['test','--locked','--manifest-path','src-tauri/Cargo.toml']);
 run('cargo',['clippy','--locked','--manifest-path','src-tauri/Cargo.toml','--all-targets','--','-D','warnings']);
 npm(['run','build']);
}
if(process.platform==='win32'&&(action==='build'||action==='installer'))run(process.execPath,['scripts/setup-presentmon.mjs']);
if(action==='build')npm(['run','desktop:build','--','--','--locked']);
if(action==='installer'){
 npm(['exec','--','tauri','build','--config','src-tauri/tauri.installer.conf.json','--','--locked']);
 const {productName,version}=JSON.parse(readFileSync(join(root,'src-tauri','tauri.conf.json'),'utf8'));
 const directory=join(target,'release','bundle','nsis');
 const installers=readdirSync(directory).filter(name=>name.startsWith(`${productName}_${version}_`)&&name.endsWith('_x64-setup.exe'));
 if(!installers.length)throw Error('The Windows build did not produce an NSIS installer');
 for(const name of installers){
  const path=join(directory,name);
  const sha256=createHash('sha256').update(readFileSync(path)).digest('hex');
  writeFileSync(`${path}.sha256`,`${sha256}  ${name}\n`);
  console.log(`Wrote ${name}.sha256`);
 }
 console.log(`Upload the setup .exe and its .sha256 to the GitHub release v${version}; Buzu verifies the download against it.`);
}
if(action==='run'){
 const executable=join(target,'release','buzu-desktop.exe');
 if(!existsSync(executable))throw Error('Release executable missing. Run npm run desktop:release first.');
 const child=spawn(executable,[],{cwd:root,env,windowsHide:true,detached:true,stdio:'ignore'});
 child.on('error',error=>{console.error(error.message);process.exitCode=1;});child.unref();
}
