import { invoke } from '@tauri-apps/api/core';
import type { AdministratorRequest, AppLink } from './computerClient';

export interface ToolBinding {
  connectionKey: string;
  source: string;
  destination: string;
  name: string;
  title: string;
  definition: string;
}
export interface Tool {
  binding: ToolBinding;
  description: string;
  inputSchema: Record<string, unknown>;
}
export type RecipeStep = { kind: 'checkResource' }
  | { kind: 'openApp'; app: AppLink }
  | { kind: 'focus' | 'reminder'; title: string; minutes: number }
  | { kind: 'tool'; binding: ToolBinding; arguments: Record<string, unknown> }
  | { kind: 'taskbarMode'; mode: string }
  | { kind: 'pomodoro'; action: string }
  | { kind: 'openWebsite'; url: string }
  | { kind: 'minimizeApps' | 'closeApps'; apps: string[] }
  | { kind: 'notificationReactions'; on: boolean };
export type Step = RecipeStep | { kind: 'administratorPowerShell'; command: boolean };
export interface RecipeInput { id: number | null; name: string; steps: RecipeStep[] }
export interface Recipe extends RecipeInput { id: number }
export type Status = 'pending' | 'running' | 'approval' | 'complete' | 'failed' | 'stopped' | 'needsReview';
export interface Entry { step: Step; status: Status; detail: string }
export interface Run { id: number; recipeId: number | null; name: string; startedAt: number; updatedAt: number; status: Status; entries: Entry[] }
export interface ActionsState {
  recipes: Recipe[];
  runs: Run[];
  stopping: number | null;
  error: string | null;
  administratorReview: { runId: number; step: number; request: AdministratorRequest } | null;
}
export type Control = { action: 'start'; recipeId: number }
  | { action: 'launch'; appId: number }
  | { action: 'resumeSession'; sessionId: number }
  | { action: 'administratorPowerShell'; request: AdministratorRequest }
  | { action: 'approve' | 'verified'; runId: number; step: number }
  | { action: 'stop' | 'continue' | 'forget'; runId: number };

export const statusText: Record<Status, string> = {
  pending: 'Pending', running: 'Running', approval: 'Needs approval', complete: 'Complete',
  failed: 'Failed', stopped: 'Stopped', needsReview: 'Verify result',
};
export function stepLabel(step: Step) {
  switch (step.kind) {
    case 'checkResource': return 'Check connected resource';
    case 'openApp': return `Open ${step.app.name}`;
    case 'administratorPowerShell': return step.command ? 'Run an elevated command' : 'Open an elevated console';
    case 'focus': return 'Start focus timer';
    case 'reminder': return 'Schedule reminder';
    case 'tool': return step.binding.title;
    case 'taskbarMode': return `Taskbar: ${step.mode}`;
    case 'pomodoro': return `Pomodoro: ${step.action}`;
    case 'openWebsite': return 'Open website';
    case 'minimizeApps': return `Minimize ${step.apps.join(', ')}`;
    case 'closeApps': return `Close ${step.apps.join(', ')}`;
    case 'notificationReactions': return `Notification reactions ${step.on ? 'on' : 'off'}`;
  }
}
/** A macro as the island shows it: its steps in plain words. */
export interface Routine { id: number; name: string; steps: string[]; confirm: boolean }
/** "Teams, discord.exe" → ['Teams', 'discord.exe'] */
export function appList(text: string): string[] {
  const seen = new Set<string>();
  return text.split(/[,،;\n]/).map(part => part.trim()).filter(part => {
    const key = part.toLowerCase();
    if (!part || seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}
export const getRoutines = () => invoke<Routine[]>('actions_routines');
export const runRoutine = (id: number, confirmed: boolean) => invoke<number>('actions_quick', { id, confirmed });
export const getActions = () => invoke<ActionsState>('actions_state');
export const saveRecipe = (recipe: RecipeInput) => invoke<number>('actions_save', { recipe });
export const removeRecipe = (id: number) => invoke<void>('actions_delete', { id });
export const controlRun = (control: Control) => invoke<number | null>('actions_control', { control });
export const discoverTools = () => invoke<Tool[]>('actions_discover_tools');
