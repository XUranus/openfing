import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

// Ensure global handlers map exists before vi.mock factory runs
const g = globalThis as any;
if (!g.__tauriHandlers) {
  g.__tauriHandlers = new Map();
}

// Mock @tauri-apps/api/core — reads from globalThis.__tauriHandlers at call time
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn((cmd: string, _args?: any) => {
    const handlers = (globalThis as any).__tauriHandlers as Map<string, (args?: any) => any>;
    if (handlers && handlers.has(cmd)) {
      return Promise.resolve(handlers.get(cmd)!(_args));
    }
    console.warn(`[mock] Unmocked command: ${cmd}`);
    return Promise.reject(new Error(`Unmocked command: ${cmd}`));
  }),
}));

// Mock @tauri-apps/api/window — stub window controls for TitleBar
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    close: vi.fn(),
    minimize: vi.fn(),
    toggleMaximize: vi.fn(),
    startDragging: vi.fn(),
  }),
}));

afterEach(() => {
  cleanup();
});
