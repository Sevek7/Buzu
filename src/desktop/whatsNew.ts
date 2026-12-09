/**
 * "What's new" after an update. Pure: the release notes are parsed from
 * CHANGELOG.md at build time (see vite.config.ts) and rendered as plain text.
 */
import {ONBOARDING_VERSION} from './onboarding';
import {compareVersions} from './updateState';

export interface ReleaseNotes{version:string;title:string;bullets:string[]}
/** A piece of one bullet: `strong` marks text that was **bold** in the changelog. */
export interface NoteSegment{text:string;strong:boolean}

const VERSION=/^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/;
export const validVersion=(value:string)=>value.length<=32&&VERSION.test(value);

/**
 * Splits CHANGELOG.md into released sections ("## Buzu 1.2.3 · …").
 * Unreleased and unversioned headings are skipped; only top-level "- " bullets
 * (with their wrapped continuation lines) are kept.
 */
export function parseChangelog(text:string):ReleaseNotes[]{
 const out:ReleaseNotes[]=[];let current:ReleaseNotes|null=null,bullet:string|null=null;
 const flush=()=>{if(current&&bullet!==null&&bullet.trim())current.bullets.push(bullet.trim());bullet=null;};
 for(const raw of text.replace(/\r\n?/g,'\n').split('\n')){
  const heading=/^##\s+(.+?)\s*$/.exec(raw);
  if(heading){
   flush();
   const title=heading[1]!,version=/^Buzu\s+v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\b/.exec(title)?.[1];
   current=version?{version,title,bullets:[]}:null;
   if(current)out.push(current);
   continue;
  }
  if(!current)continue;
  if(/^#\s/.test(raw)){flush();current=null;continue;}
  const item=/^[-*]\s+(.*)$/.exec(raw);
  if(item){flush();bullet=item[1]!;continue;}
  if(bullet!==null&&/^\s+\S/.test(raw)){bullet+=' '+raw.trim();continue;}
  flush();
 }
 flush();
 return out;
}

export const notesFor=(all:readonly ReleaseNotes[],version:string)=>all.find(n=>n.version===version.replace(/^v/i,''))??null;

/** Plain-text segments of a bullet; only **bold** is recognized, nothing is HTML. */
export function noteSegments(bullet:string):NoteSegment[]{
 const out:NoteSegment[]=[];
 bullet.split(/(\*\*[^*]+\*\*)/).forEach(part=>{
  if(!part)return;
  const strong=/^\*\*[^*]+\*\*$/.test(part);
  out.push({text:strong?part.slice(2,-2):part,strong});
 });
 return out;
}
export const plainNote=(bullet:string)=>noteSegments(bullet).map(s=>s.text).join('');

/** Long bullets collapse to their first sentence (or about `limit` characters). */
export function noteSummary(bullet:string,limit=180):{short:string;long:boolean}{
 const plain=plainNote(bullet);
 if(plain.length<=limit)return {short:plain,long:false};
 const sentence=/^.{40,}?[.!?](?=\s)/.exec(plain)?.[0];
 if(sentence&&sentence.length<=limit+40)return {short:sentence,long:true};
 const cut=plain.slice(0,limit),space=cut.lastIndexOf(' ');
 return {short:`${(space>limit/2?cut.slice(0,space):cut).replace(/[\s,;:·–-]+$/,'')}…`,long:true};
}

export type WhatsNewDecision='show'|'record'|'none';
/**
 * Decides once per launch, from the persisted last-seen version:
 * - fresh installs and anyone still due the first-run tour only record this version;
 * - an older recorded version means an update happened: show the card once;
 * - a newer recorded version (downgrade) or a damaged value is re-recorded silently.
 */
export function whatsNewDecision(input:{seen:string;current:string;onboardingVersion:number}):WhatsNewDecision{
 const {seen,current}=input;
 if(!validVersion(current))return 'none';
 if(seen===current)return 'none';
 if(!validVersion(seen)||input.onboardingVersion<ONBOARDING_VERSION)return 'record';
 return compareVersions(current,seen)>0?'show':'record';
}
