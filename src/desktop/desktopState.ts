import type {FrameRateLimit} from '../animation/AnimationController';
import type {FlameOutfit} from '../flame/flameOutfit';
import {desktopPolicyDefaults,desktopRuntimeDefaults,type DesktopPreferences,type DesktopRuntime} from './desktopPolicy';
import type {DockTheme} from './dockPreferences';
import type {IslandActivation} from './islandInteraction';
import {mediaDefaults,type MediaPreferences} from './mediaClient';

export interface IslandSettings {width:number;shape:'capsule'|'rounded';theme:DockTheme;activation:IslandActivation;shortcut:string;offsetX:number;offsetY:number;volume:number;tracking:'off'|'eyes'|'head';}
export type TaskbarEdge = 'bottom' | 'left' | 'right';
export type TaskbarBehavior = 'float' | 'reserve' | 'hide';
export type DockQuickChange = { kind: 'scale'; value: number } | { kind: 'edge'; value: TaskbarEdge }
  | { kind: 'behavior'; value: TaskbarBehavior } | { kind: 'genieMinimize'; value: boolean };
export interface TaskbarSettings { enabled:boolean;scale:number;display:string;floatOverWindows:boolean;genieMinimize:boolean;edge:TaskbarEdge;smartHide:boolean }
export const taskbarDefaults=():TaskbarSettings=>({enabled:true,scale:65,display:'all',floatOverWindows:false,genieMinimize:true,edge:'bottom',smartHide:true});

export interface DesktopSettings {
 monitor:string|null;width:number;headOnly:boolean;fps:FrameRateLimit;outfit:FlameOutfit;muted:boolean;dashboardTheme:DockTheme;island:IslandSettings;companion:CompanionPreferences;desktop:DesktopPreferences;taskbar:TaskbarSettings;
}
export interface CompanionPreferences {
 card:'quiet'|'clock'|'status'|'nectar'|'media';personality:'quiet'|'balanced'|'playful';idleMotion:boolean;peekEdge:'left'|'right';eco:boolean;ecoOnBattery:boolean;privacy:boolean;reducedMotion:boolean;interfaceSounds:boolean;mood:boolean;greet:boolean;widgetWeather:boolean;widgetSystem:boolean;widgetCountdown:boolean;weatherUnit:'c'|'f';autoUpdate:boolean;onboardingVersion:number;seenVersion:string;media:MediaPreferences;colors:Partial<Record<FlameOutfit,string>>;
}
export const companionDefaults=():CompanionPreferences=>({card:'quiet',personality:'balanced',idleMotion:true,peekEdge:'right',eco:false,ecoOnBattery:false,privacy:false,reducedMotion:false,interfaceSounds:true,mood:true,greet:true,widgetWeather:false,widgetSystem:true,widgetCountdown:true,weatherUnit:'c',autoUpdate:false,onboardingVersion:0,seenVersion:'',media:mediaDefaults(),colors:{}});
export interface DesktopSnapshot {settings:DesktopSettings;paused:boolean;visible:boolean;suspended:boolean;expanded:boolean;panelRevision:number;shortcutAvailable:boolean;settingsRevision:number;runtimeRevision:number;peeked:boolean;onBattery:boolean;batteryPercent:number|null;desktop:DesktopRuntime;}
// Fresh-install defaults mirror Settings::default in main.rs (the owner's tuned setup, 9 December 2026).
export const desktopDefaults=():DesktopSnapshot=>({settings:{monitor:null,width:220,headOnly:true,fps:30,outfit:'explorer',muted:false,dashboardTheme:'glass',island:{width:260,shape:'capsule',theme:'glass',activation:'hover',shortcut:'Ctrl+Alt+B',offsetX:0,offsetY:12,volume:100,tracking:'head'},companion:{...companionDefaults(),widgetWeather:true,autoUpdate:true,media:{...mediaDefaults(),enabled:true}},desktop:{...desktopPolicyDefaults(),placement:'smart'},taskbar:{...taskbarDefaults(),genieMinimize:false}},paused:false,visible:true,suspended:false,expanded:false,panelRevision:0,shortcutAvailable:false,settingsRevision:0,runtimeRevision:0,peeked:false,onBattery:false,batteryPercent:null,desktop:desktopRuntimeDefaults()});
export const ecoActive=(s:DesktopSnapshot)=>s.settings.companion.eco||(s.settings.companion.ecoOnBattery&&s.onBattery);
export const desktopFrameRate=(s:DesktopSnapshot):FrameRateLimit=>ecoActive(s)?15:s.settings.fps;
/** Visibility/power never clears the user's explicit pause choice. */
export const shouldPauseDesktop=(value:Pick<DesktopSnapshot,'paused'|'visible'|'suspended'>)=>value.paused||!value.visible||value.suspended;

/** Native positions are physical client pixels, not screen-logical coordinates.
 * WebView DPR is authoritative even with mixed-DPI screens or page scaling. */
export function desktopPointerClient(point:{x:number;y:number},dpr:number):{x:number;y:number}|null {
 if(!Number.isFinite(point.x)||!Number.isFinite(point.y))return null;
 const scale=Number.isFinite(dpr)&&dpr>0?dpr:1;
 return{x:point.x/scale,y:point.y/scale};
}
