import { invoke } from '@tauri-apps/api/core';

export interface AppLink { id: number; name: string; path: string }
export interface Program { app: AppLink; aliases: string[] }
export interface WorkSession { id: number; name: string; apps: AppLink[]; chatId: string | null; updatedAt: number }
export interface ComputerState { programs: Program[]; sessions: WorkSession[]; error: string | null; administratorPowerShell: boolean; directAppLaunch: boolean; registeredAppLaunch: boolean; desktopActions: boolean }
export type AdministratorRequest = { mode: 'console' } | { mode: 'command'; script: string; keepOpen: boolean };
export interface PickedApp { token: number; name: string; path: string }
export interface SessionInput { id: number | null; name: string; appIds: number[]; chatId: string | null }

export const getComputerState = () => invoke<ComputerState>('computer_state');
export const pickApp = () => invoke<PickedApp | null>('computer_pick');
export const allowApp = (token: number, name: string, aliases: string[]) => invoke<AppLink>('computer_allow', { token, name, aliases });
export const revokeApp = (id: number) => invoke<void>('computer_revoke', { id });
export const saveSession = (input: SessionInput) => invoke<number>('computer_save_session', { input });
export const deleteSession = (id: number) => invoke<void>('computer_delete_session', { id });
export const setAdministratorPowerShell = (enabled: boolean) => invoke<void>('computer_admin_powershell', { enabled });
export const setDirectAppLaunch = (enabled: boolean) => invoke<void>('computer_direct_app_launch', { enabled });
export const setRegisteredAppLaunch = (enabled: boolean) => invoke<void>('computer_registered_app_launch', { enabled });
export const setDesktopActions = (enabled: boolean) => invoke<void>('computer_desktop_actions', { enabled });
