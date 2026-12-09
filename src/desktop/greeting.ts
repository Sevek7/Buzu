/** Pure greeting text for the island. The caller omits the name under Privacy Shield. */
export interface GreetingInput {name?:string|null;hour:number;birthday?:boolean}
export type GreetingPeriod='morning'|'afternoon'|'evening'|'late';
export function greetingPeriod(hour:number):GreetingPeriod{
 const h=((Math.floor(hour)%24)+24)%24;
 if(h>=5&&h<12)return 'morning';
 if(h>=12&&h<17)return 'afternoon';
 if(h>=17&&h<22)return 'evening';
 return 'late';
}
export function greetingText({name,hour,birthday=false}:GreetingInput):string{
 const who=(name??'').replace(/\s+/g,' ').trim().slice(0,40);
 const to=who?`, ${who}`:'';
 if(birthday)return `Happy birthday${to}!`;
 switch(greetingPeriod(hour)){
  case 'morning':return `Good morning${to}!`;
  case 'afternoon':return `Good afternoon${to}!`;
  case 'evening':return `Good evening${to}!`;
  default:return `Still up${to}?`;
 }
}
