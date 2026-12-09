import type {MoodWeather} from './mood';

export interface WidgetLocation {name:string;detail:string;latitude:number;longitude:number}
export interface WidgetCountdown {label:string;targetMs:number}
export interface WidgetState {location:WidgetLocation|null;countdown:WidgetCountdown|null}
/** Native weather; temperatures in Celsius. */
export interface WidgetWeather {location:string;temperature:number;high:number|null;low:number|null;code:number;isDay:boolean;fetchedMs:number}
export interface SystemLoad {cpu:number|null;memoryUsed:number;memoryTotal:number}
export type WeatherKind='clear'|'partly'|'cloudy'|'fog'|'drizzle'|'rain'|'snow'|'storm';

/** WMO weather interpretation codes used by Open-Meteo. */
export function weatherKind(code:number):WeatherKind{
 if(code<=1)return 'clear';
 if(code===2)return 'partly';
 if(code===3)return 'cloudy';
 if(code===45||code===48)return 'fog';
 if(code>=51&&code<=57)return 'drizzle';
 if((code>=61&&code<=67)||(code>=80&&code<=82))return 'rain';
 if((code>=71&&code<=77)||code===85||code===86)return 'snow';
 if(code>=95)return 'storm';
 return 'cloudy';
}
const labels:Record<WeatherKind,string>={clear:'Clear',partly:'Partly cloudy',cloudy:'Cloudy',fog:'Foggy',drizzle:'Drizzle',rain:'Rain',snow:'Snow',storm:'Thunderstorm'};
export const weatherLabel=(code:number,isDay=true)=>{const kind=weatherKind(code);return kind==='clear'&&isDay?'Sunny':labels[kind];};
export function weatherIcon(code:number,isDay:boolean):string{
 const kind=weatherKind(code);
 return kind==='clear'?(isDay?'☀️':'🌙'):kind==='partly'?(isDay?'⛅':'☁️'):kind==='cloudy'?'☁️':kind==='fog'?'🌫️':kind==='snow'?'❄️':kind==='storm'?'⛈️':'🌧️';
}
/** Mood input: precipitation first, then heat/cold, then sky. */
export function weatherMood(weather:Pick<WidgetWeather,'code'|'temperature'>|null):MoodWeather|null{
 if(!weather)return null;
 const kind=weatherKind(weather.code);
 if(kind==='snow')return 'snow';
 if(kind==='rain'||kind==='drizzle'||kind==='storm')return 'rain';
 if(weather.temperature>=32)return 'hot';
 if(weather.temperature<=5)return 'cold';
 return kind==='clear'?'clear':'cloudy';
}
export const temperature=(celsius:number,unit:'c'|'f')=>`${Math.round(unit==='f'?celsius*9/5+32:celsius)}°`;
export function remaining(ms:number):string{
 const total=Math.max(0,Math.ceil(ms/1000)),d=Math.floor(total/86400),h=Math.floor(total%86400/3600),m=Math.floor(total%3600/60),s=total%60;
 const two=(n:number)=>String(n).padStart(2,'0');
 if(d>0)return `${d}d ${h}h ${two(m)}m`;
 return h>0?`${h}:${two(m)}:${two(s)}`:`${two(m)}:${two(s)}`;
}
export const gigabytes=(bytes:number)=>`${(bytes/1024**3).toFixed(bytes>=10*1024**3?0:1)} GB`;
export const memoryPercent=(load:SystemLoad)=>load.memoryTotal>0?Math.round(100*load.memoryUsed/load.memoryTotal):0;
/** A countdown that ends within the next delay can schedule its one-shot finish; setTimeout caps at ~24.8 days. */
export const finishDelay=(targetMs:number,now:number)=>Math.min(Math.max(0,targetMs-now),2**31-1);
