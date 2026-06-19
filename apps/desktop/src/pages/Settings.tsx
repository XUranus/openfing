import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Settings as SettingsIcon, Save } from "lucide-react";

interface AppSettings {
  theme: string;
  scan_timeout_ms: number;
  port_scan_concurrency: number;
  auto_scan_on_start: boolean;
  notify_new_devices: boolean;
  db_path: string;
}

export default function Settings() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    loadSettings();
  }, []);

  async function loadSettings() {
    try {
      const s = await invoke<AppSettings>("get_settings");
      setSettings(s);
    } catch (e) {
      console.error("Failed to load settings:", e);
    }
  }

  async function saveSettings() {
    if (!settings) return;
    try {
      await invoke("save_settings", { settings });
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (e) {
      console.error("Failed to save settings:", e);
    }
  }

  if (!settings) return <div>Loading...</div>;

  return (
    <div className="settings-page">
      <header className="page-header">
        <h2><SettingsIcon size={20} /> Settings</h2>
        <button className="btn btn-primary" onClick={saveSettings}>
          <Save size={16} /> {saved ? "Saved!" : "Save"}
        </button>
      </header>

      <div className="settings-form">
        <div className="setting-group">
          <h3>Appearance</h3>
          <div className="setting-row">
            <label>Theme</label>
            <select
              value={settings.theme}
              onChange={(e) => setSettings({ ...settings, theme: e.target.value })}
            >
              <option value="system">System</option>
              <option value="light">Light</option>
              <option value="dark">Dark</option>
            </select>
          </div>
        </div>

        <div className="setting-group">
          <h3>Scanning</h3>
          <div className="setting-row">
            <label>Scan Timeout (ms)</label>
            <input
              type="number"
              value={settings.scan_timeout_ms}
              onChange={(e) =>
                setSettings({ ...settings, scan_timeout_ms: parseInt(e.target.value) })
              }
            />
          </div>
          <div className="setting-row">
            <label>Port Scan Concurrency</label>
            <input
              type="number"
              value={settings.port_scan_concurrency}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  port_scan_concurrency: parseInt(e.target.value),
                })
              }
            />
          </div>
          <div className="setting-row">
            <label>Auto Scan on Start</label>
            <input
              type="checkbox"
              checked={settings.auto_scan_on_start}
              onChange={(e) =>
                setSettings({ ...settings, auto_scan_on_start: e.target.checked })
              }
            />
          </div>
        </div>

        <div className="setting-group">
          <h3>Notifications</h3>
          <div className="setting-row">
            <label>Notify on New Devices</label>
            <input
              type="checkbox"
              checked={settings.notify_new_devices}
              onChange={(e) =>
                setSettings({ ...settings, notify_new_devices: e.target.checked })
              }
            />
          </div>
        </div>

        <div className="setting-group">
          <h3>Storage</h3>
          <div className="setting-row">
            <label>Database Path</label>
            <input
              type="text"
              value={settings.db_path}
              onChange={(e) => setSettings({ ...settings, db_path: e.target.value })}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
