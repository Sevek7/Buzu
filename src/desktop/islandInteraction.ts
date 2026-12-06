export type IslandActivation='hover'|'click'|'shortcut';
/** Shell-only timers; the character keeps its original single animation clock. */
export class IslandInteraction {
 private openTimer:ReturnType<typeof setTimeout>|undefined;
 private closeTimer:ReturnType<typeof setTimeout>|undefined;
 private inside=false;private locked=false;private disposed=false;private hoverRequested=false;private mode:IslandActivation='hover';
 constructor(private request:(expanded:boolean)=>void,private current:()=>boolean){}
 private clear(){clearTimeout(this.openTimer);clearTimeout(this.closeTimer);}
 configure(mode:IslandActivation){this.clear();this.mode=mode;}
 enter(){this.inside=true;this.clear();if(this.mode==='hover'&&!this.current())this.openTimer=setTimeout(()=>{if(!this.disposed&&this.inside){this.hoverRequested=true;this.request(true);}},240);}
 leave(){this.inside=false;this.scheduleClose();}
 private scheduleClose(){this.clear();if(this.mode==='hover'&&!this.locked&&this.current())this.closeTimer=setTimeout(()=>{if(!this.disposed&&!this.inside&&!this.locked)this.request(false);},420);}
 lock(value:boolean){this.locked=value;if(value)this.clear();else if(!this.inside)this.scheduleClose();}
 click(){if(this.mode==='click')this.toggle();}
 toggle(){this.clear();this.hoverRequested=false;if(!this.disposed)this.request(!this.current());}
 changed(){this.clear();const hover=this.hoverRequested;this.hoverRequested=false;if(hover&&!this.inside)this.scheduleClose();}
 destroy(){this.disposed=true;this.clear();}
}

export function shortcutFromEvent(event:Pick<KeyboardEvent,'code'|'ctrlKey'|'altKey'|'shiftKey'|'metaKey'>):string|null {
 if(!event.ctrlKey&&!event.altKey&&!event.metaKey)return null;
 const key=event.code==='Backquote'?'`':/^Key[A-Z]$/.test(event.code)?event.code.slice(3):/^Digit\d$/.test(event.code)?event.code.slice(5):/^(F[1-9]|F1[0-2]|Space)$/.test(event.code)?event.code:null;
 return key?[event.ctrlKey?'Ctrl':'',event.altKey?'Alt':'',event.shiftKey?'Shift':'',event.metaKey?'Win':'',key].filter(Boolean).join('+'):null;
}
