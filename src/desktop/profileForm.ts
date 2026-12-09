/** Shared by About You and the first-run tour so both edit the same profile the same way. */
export interface Profile{name:string;likes:string[];birthday:{month:number;day:number}|null;shareWithCloud:boolean}
export const MAX_LIKES=12;
export const profileMonths=['January','February','March','April','May','June','July','August','September','October','November','December'] as const;
export const emptyProfile=():Profile=>({name:'',likes:[],birthday:null,shareWithCloud:false});
export const copyProfile=(p:Profile):Profile=>({...p,likes:[...p.likes],birthday:p.birthday&&{...p.birthday}});
export const daysInMonth=(month:number)=>month===2?29:[4,6,9,11].includes(month)?30:31;
export const cleanName=(text:string)=>text.replace(/\s+/g,' ').trim().slice(0,40);
/** Returns the likes with `text` added, or the same list when it is empty, a duplicate or full. */
export function addLike(likes:readonly string[],text:string):string[]{
 const item=text.replace(/\s+/g,' ').trim().slice(0,32);
 if(!item||likes.length>=MAX_LIKES||likes.some(x=>x.toLowerCase()===item.toLowerCase()))return [...likes];
 return [...likes,item];
}
/** Choosing a month keeps the day valid; month 0 clears the birthday. */
export function withBirthdayMonth(birthday:Profile['birthday'],month:number):Profile['birthday']{
 return month?{month,day:Math.min(birthday?.day??1,daysInMonth(month))}:null;
}
