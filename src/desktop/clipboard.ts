// Clipboard history: types and pure display helpers. The native side owns
// recording, encryption, expiry and putting items back.
export type ClipboardKind='text'|'image'|'files';
export interface ClipboardItem{id:number;at:number;kind:ClipboardKind;preview:string;files:string[];count:number;width:number;height:number;thumb:string;app:string}
export interface ClipboardConfig{enabled:boolean;paused:boolean;limit:number;days:number;shortcutEnabled:boolean;shortcut:string;noticeSeen:boolean}
export interface ClipboardState{config:ClipboardConfig;shortcuts:string[];items:ClipboardItem[];private:boolean;listening:boolean;pasteTarget:string|null;error:string|null}

export const clipboardLimits=[10,25,50,100,200] as const;
export const clipboardDays=[1,3,7,14,30] as const;

/** "now", "5 min ago", "3 h ago", "yesterday", "4 days ago". */
export function timeAgo(at:number,now:number):string{
 const minutes=Math.max(0,Math.floor((now-at)/60_000));
 if(minutes<1)return 'now';
 if(minutes<60)return `${minutes} min ago`;
 const hours=Math.floor(minutes/60);
 if(hours<24)return `${hours} h ago`;
 const days=Math.floor(hours/24);
 return days===1?'yesterday':`${days} days ago`;
}

/** One line describing the item for lists and screen readers. */
export function itemLabel(item:ClipboardItem):string{
 if(item.kind==='image')return item.width&&item.height?`Picture · ${item.width}×${item.height}`:'Picture';
 if(item.kind==='files'){
  const names=item.files.join(', ')+(item.count>item.files.length?`, +${item.count-item.files.length} more`:'');
  return `${item.count===1?'File':`${item.count} files`}: ${names}`;
 }
 return item.preview.replace(/\s+/g,' ').trim();
}

/** Program name for display: "chrome.exe" → "chrome". */
export const appName=(app:string)=>app.replace(/\.exe$/i,'');

export function filterItems(items:ClipboardItem[],query:string):ClipboardItem[]{
 const q=query.trim().toLowerCase();
 if(!q)return items;
 return items.filter(item=>itemLabel(item).toLowerCase().includes(q)||item.app.toLowerCase().includes(q)||(q==='picture'&&item.kind==='image'));
}
