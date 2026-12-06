import {supportsLanguage,languageOptions,type SpeechConfig,type SpeechModel} from './speechClient';
const names=new Intl.DisplayNames(['en'],{type:'language'});
export function languageName(code:string){const fallback=({ba:'Bashkir',bo:'Tibetan'} as Record<string,string>)[code];try{const name=names.of(code);return name&&name!==code?name:fallback??code;}catch{return fallback??code;}}
export function languageKey(code:string){const base=code.toLowerCase().split('-')[0]!;return ({tl:'fil',no:'nb',iw:'he',jw:'jv'} as Record<string,string>)[base]??base;}
export const supportedLanguages=(m:SpeechModel)=>[...new Set(languageOptions(m).map(languageKey))];
export const downloadedQuants=(m:SpeechModel)=>Object.keys(m.files).filter(q=>m.files[q]!.installed);
export const modelBytes=(m:SpeechModel)=>Object.values(m.files).filter(f=>f.installed).reduce((sum,f)=>sum+f.size,0);
export const quantOrder=(m:SpeechModel)=>Object.keys(m.files).sort((a,b)=>m.files[b]!.size-m.files[a]!.size);
export const quantLabel=(q:string)=>({Q8_0:'Balanced',Q6_K:'Smaller',Q5_K_M:'Compact',Q4_K_M:'Smallest',F16:'High precision',BF16:'High precision',F32:'Full precision'} as Record<string,string>)[q]??q;
export function preferredQuant(m:SpeechModel,config:SpeechConfig,installed:boolean){const qs=quantOrder(m).filter(q=>m.files[q]!.installed===installed);return qs.includes(config.model===m.id?config.quant:'')?config.quant:qs.includes(m.quant)?m.quant:qs[0]??m.quant;}
export function activateConfig(c:SpeechConfig,m:SpeechModel,quant:string):SpeechConfig {if(!m.files[quant]?.installed)throw Error('Download this size before using it.');return {...c,model:m.id,quant,language:supportsLanguage(m,c.language)?c.language:'auto'};}
export function reference(m:SpeechModel,language:string,quant=m.quant){
 const b=m.benchmarks;if(!b||b.quant!==quant)return {} as {error?:number;accuracy?:number;cpuSpeed?:number;speed?:number};
 const error=b.errors[languageKey(language)],cpu=b.cpuSpeed;
 const validError=typeof error==='number'&&Number.isFinite(error)&&error>=0;
 const validSpeed=typeof cpu==='number'&&Number.isFinite(cpu)&&cpu>0;
 return {error:validError?error:undefined,accuracy:validError?Math.round(100*Math.exp(-error/15)):undefined,cpuSpeed:validSpeed?cpu:undefined,speed:validSpeed?Math.round(100*(1-Math.exp(-cpu/8))):undefined};
}
export type ModelSort='recommended'|'size'|'accuracy'|'speed';
export function filterModels(models:SpeechModel[],query:string,language:string){const words=query.toLowerCase().trim().split(/\s+/).filter(Boolean);return models.filter(m=>(!language||supportedLanguages(m).includes(languageKey(language)))&&words.every(word=>`${m.name} ${m.id} ${m.family} ${m.description} ${supportedLanguages(m).map(languageName).join(' ')}`.toLowerCase().includes(word)));}
export function sortModels(models:SpeechModel[],sort:ModelSort,language:string,activeId:string){return [...models].sort((a,b)=>{
 if(a.id===b.id)return 0;if(a.id===activeId)return -1;if(b.id===activeId)return 1;
 if(sort==='size')return a.files[a.quant]!.size-b.files[b.quant]!.size;
 if(sort==='accuracy'||sort==='speed'){const key=sort==='accuracy'?'accuracy':'speed';return (reference(b,language)[key]??-1)-(reference(a,language)[key]??-1)||a.name.localeCompare(b.name);}
 const rank=(m:SpeechModel)=>m.id==='whisper-small'||m.id==='parakeet-unified-en-0.6b'?0:m.curated?1:2;return rank(a)-rank(b);
});}
