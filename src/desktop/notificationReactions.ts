/** Notification reactions: native watches Windows notifications; these types
 * and helpers only shape what the island and Settings show. */
export interface NotifyApp {id:string;name:string}
export interface NotifyConfig {enabled:boolean;allApps:boolean;apps:NotifyApp[];showText:boolean}
export interface NotifyState {config:NotifyConfig;access:'allowed'|'denied'|'unspecified'|'unavailable';listening:boolean;recent:NotifyApp[];error:string|null}
export interface NotifyReaction {app:string;title:string;body:string;count:number}

/** The bubble Buzu shows: app name only when the text is hidden. */
export function reactionText(r:NotifyReaction):string{
 if(r.count>1)return `${r.count} new notifications · ${r.app}`;
 const message=[r.title,r.body].filter(Boolean).join(': ');
 return message?`${r.app} · ${message}`:`New notification from ${r.app}`;
}
/** Chosen apps first, then recently seen ones that aren't chosen yet. */
export function appChoices(config:NotifyConfig,recent:NotifyApp[]):Array<NotifyApp&{chosen:boolean}>{
 const chosen=config.apps.map(app=>({...app,chosen:true}));
 const ids=new Set(config.apps.map(app=>app.id.toLowerCase()));
 return [...chosen,...recent.filter(app=>!ids.has(app.id.toLowerCase())).map(app=>({...app,chosen:false}))];
}
export function toggleApp(config:NotifyConfig,app:NotifyApp,on:boolean):NotifyConfig{
 const rest=config.apps.filter(item=>item.id.toLowerCase()!==app.id.toLowerCase());
 return {...config,apps:on?[...rest,app]:rest};
}
