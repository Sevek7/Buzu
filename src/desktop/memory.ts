/** Buzu's memory (opt-in, encrypted natively): the dashboard's view of it. */
export interface MemoryItem{id:number;text:string;created:number;used:number}
export interface MemoryState{enabled:boolean;items:MemoryItem[];max:number;problem:string|null}
/** "today", "yesterday" or a short date. */
export function memoryDate(at:number,now=Date.now()){
 const day=(t:number)=>{const d=new Date(t);return new Date(d.getFullYear(),d.getMonth(),d.getDate()).getTime();};
 const days=Math.round((day(now)-day(at))/86_400_000);
 if(days<=0)return 'today';
 if(days===1)return 'yesterday';
 return new Date(at).toLocaleDateString([], {day:'numeric',month:'short',year:days>300?'numeric':undefined});
}
