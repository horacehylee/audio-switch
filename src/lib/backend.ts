import { invoke } from '@tauri-apps/api/core';

export interface Device {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface Settings {
  hotkey: string;
  /** Exactly two pinned device ids; toggling swaps the current default to the other. */
  devices: [string, string];
  autostart: boolean;
}

export interface AppState {
  devices: Device[];
  settings: Settings;
}

export type Screen = 'status' | 'settings';

export const getState = () => invoke<AppState>('get_state');
export const listEndpoints = () => invoke<Device[]>('list_endpoints');
export const toggleDefault = () => invoke<AppState>('toggle_default');
export const setDefault = (id: string) => invoke<AppState>('set_default', { id });
export const setSettings = (settings: Settings) => invoke<AppState>('set_settings', { settings });
export const setPanelScreen = (screen: Screen) => invoke<void>('set_panel_screen', { screen });
