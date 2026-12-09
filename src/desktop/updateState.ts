/** Native update status (see src-tauri/src/updates.rs). */
export interface UpdateStatus {
 currentVersion:string;checking:boolean;installing:boolean;verifying:boolean;
 downloaded:number;total:number|null;lastCheckMs:number|null;result:string|null;
 /** installable: the release has a Windows setup plus its .sha256 checksum. */
 available:{version:string;notes:string;date:string|null;installable:boolean}|null;
}
/** Compares dotted versions numerically, ignoring a leading v and any pre-release suffix. */
export function compareVersions(a:string,b:string):number{
 const parts=(v:string)=>v.trim().replace(/^v/i,'').split(/[-+]/)[0]!.split('.').map(x=>Number.parseInt(x,10)||0);
 const x=parts(a),y=parts(b);
 for(let i=0;i<Math.max(x.length,y.length);i++){const d=(x[i]??0)-(y[i]??0);if(d)return Math.sign(d);}
 return 0;
}
export function lastChecked(ms:number|null,now:number):string{
 if(ms===null)return 'Never checked';
 const minutes=Math.floor(Math.max(0,now-ms)/60_000);
 if(minutes<1)return 'Checked just now';
 if(minutes<60)return `Checked ${minutes} minute${minutes===1?'':'s'} ago`;
 const hours=Math.floor(minutes/60);
 if(hours<24)return `Checked ${hours} hour${hours===1?'':'s'} ago`;
 const days=Math.floor(hours/24);
 return `Checked ${days} day${days===1?'':'s'} ago`;
}
export function progressText(s:Pick<UpdateStatus,'downloaded'|'total'>&{verifying?:boolean}):string{
 if(s.verifying)return 'Checking the download…';
 const mb=(n:number)=>`${(n/1024/1024).toFixed(1)} MB`;
 if(!s.total)return `Downloading… ${mb(s.downloaded)}`;
 return `Downloading… ${Math.min(100,Math.round(100*s.downloaded/s.total))}% of ${mb(s.total)}`;
}
/** An offered update is shown only when it is really newer than this build. */
export const newer=(s:UpdateStatus)=>!!s.available&&compareVersions(s.available.version,s.currentVersion)>0;
