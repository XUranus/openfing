import { type } from "@tauri-apps/plugin-os";

let platform: string;

try {
  platform = type();
} catch {
  // Fallback for test environment (jsdom) where Tauri IPC is unavailable
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("mac")) platform = "macos";
  else if (ua.includes("win")) platform = "windows";
  else if (ua.includes("android")) platform = "android";
  else platform = "linux";
}

export const isMac = platform === "macos";
export const isWindows = platform === "windows";
export const isLinux = platform === "linux";
export const isAndroid = platform === "android";
