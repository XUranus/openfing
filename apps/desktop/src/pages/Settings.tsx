import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Settings as SettingsIcon, Save, AlertTriangle } from "lucide-react";
import type { AppSettings } from "../types";
import { applyTheme } from "../utils/theme";
import { useTranslation, localeOptions } from "../i18n";

export default function Settings() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { t, locale, setLocale } = useTranslation();

  useEffect(() => {
    loadSettings();
  }, []);

  // Apply theme when settings change
  useEffect(() => {
    if (settings) applyTheme(settings.theme);
  }, [settings?.theme]);

  async function loadSettings() {
    try {
      const s = await invoke<AppSettings>("get_settings");
      setSettings(s);
    } catch (e) {
      setError(String(e));
    }
  }

  async function saveSettings() {
    if (!settings) return;
    setError(null);
    try {
      await invoke("save_settings", { settings });
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (e) {
      setError(String(e));
    }
  }

  function parseIntSafe(value: string, fallback: number): number {
    const n = parseInt(value, 10);
    return isNaN(n) || n < 0 ? fallback : n;
  }

  if (!settings) return <div>{t("common.loading")}</div>;

  return (
    <div className="settings-page">
      <header className="page-header">
        <h2><SettingsIcon size={18} /> {t("settings.title")}</h2>
        <button className="btn btn-primary" onClick={saveSettings}>
          <Save size={16} /> {saved ? t("common.saved") : t("common.save")}
        </button>
      </header>

      {error && (
        <div className="error-banner">
          <AlertTriangle size={16} />
          <span>{error}</span>
        </div>
      )}

      <div className="settings-form">
        <div className="setting-group">
          <h3>{t("settings.appearance")}</h3>
          <div className="setting-row">
            <label>{t("settings.language")}</label>
            <select
              value={locale}
              onChange={(e) => setLocale(e.target.value as any)}
            >
              {localeOptions.map((opt) => (
                <option key={opt.value} value={opt.value}>{opt.label}</option>
              ))}
            </select>
          </div>
          <div className="setting-row">
            <label>{t("settings.theme")}</label>
            <select
              value={settings.theme}
              onChange={(e) => setSettings({ ...settings, theme: e.target.value })}
            >
              <option value="system">{t("settings.themeSystem")}</option>
              <option value="light">{t("settings.themeLight")}</option>
              <option value="dark">{t("settings.themeDark")}</option>
            </select>
          </div>
        </div>

        <div className="setting-group">
          <h3>{t("settings.scanning")}</h3>
          <div className="setting-row">
            <label>{t("settings.scanTimeout")}</label>
            <input
              type="number"
              value={settings.scan_timeout_ms}
              onChange={(e) =>
                setSettings({ ...settings, scan_timeout_ms: parseIntSafe(e.target.value, 5000) })
              }
            />
          </div>
          <div className="setting-row">
            <label>{t("settings.portConcurrency")}</label>
            <input
              type="number"
              value={settings.port_scan_concurrency}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  port_scan_concurrency: parseIntSafe(e.target.value, 200),
                })
              }
            />
          </div>
          <div className="setting-row">
            <label>{t("settings.autoScan")}</label>
            <input
              type="checkbox"
              checked={settings.auto_scan_on_start}
              onChange={(e) =>
                setSettings({ ...settings, auto_scan_on_start: e.target.checked })
              }
            />
          </div>
          <div className="setting-row">
            <label>{t("settings.extendedPorts")}</label>
            <input
              type="checkbox"
              checked={settings.use_extended_ports}
              onChange={(e) =>
                setSettings({ ...settings, use_extended_ports: e.target.checked })
              }
            />
          </div>
          <div className="setting-row">
            <label>{t("settings.autoScanInterval")}</label>
            <select
              value={settings.auto_scan_interval_secs}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  auto_scan_interval_secs: parseInt(e.target.value),
                })
              }
            >
              <option value={0}>{t("settings.intervalOff")}</option>
              <option value={300}>{t("settings.interval5min")}</option>
              <option value={900}>{t("settings.interval15min")}</option>
              <option value={1800}>{t("settings.interval30min")}</option>
              <option value={3600}>{t("settings.interval1hr")}</option>
              <option value={21600}>{t("settings.interval6hr")}</option>
            </select>
          </div>
        </div>

        <div className="setting-group">
          <h3>{t("settings.security")}</h3>
          <div className="setting-row">
            <label>
              {t("settings.autoBlock")}
              <span className="setting-hint">
                {t("settings.autoBlockHint")}
              </span>
            </label>
            <input
              type="checkbox"
              checked={settings.auto_block_unknown}
              onChange={(e) =>
                setSettings({ ...settings, auto_block_unknown: e.target.checked })
              }
            />
          </div>
        </div>

        <div className="setting-group">
          <h3>{t("settings.notifications")}</h3>
          <div className="setting-row">
            <label>{t("settings.notifyNewDevices")}</label>
            <input
              type="checkbox"
              checked={settings.notify_new_devices}
              onChange={(e) =>
                setSettings({ ...settings, notify_new_devices: e.target.checked })
              }
            />
          </div>
          <div className="setting-row">
            <label>
              {t("settings.emailNotifications")}
              <span className="setting-hint">{t("settings.emailHint")}</span>
            </label>
            <input
              type="checkbox"
              checked={settings.email_enabled}
              onChange={(e) =>
                setSettings({ ...settings, email_enabled: e.target.checked })
              }
            />
          </div>
          {settings.email_enabled && (
            <>
              <div className="setting-row">
                <label>{t("settings.smtpServer")}</label>
                <input
                  type="text"
                  value={settings.smtp_server}
                  placeholder="smtp.gmail.com"
                  onChange={(e) => setSettings({ ...settings, smtp_server: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <label>{t("settings.smtpPort")}</label>
                <input
                  type="number"
                  value={settings.smtp_port}
                  onChange={(e) =>
                    setSettings({ ...settings, smtp_port: parseIntSafe(e.target.value, 587) })
                  }
                />
              </div>
              <div className="setting-row">
                <label>{t("settings.smtpUsername")}</label>
                <input
                  type="text"
                  value={settings.smtp_username}
                  onChange={(e) => setSettings({ ...settings, smtp_username: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <label>{t("settings.smtpPassword")}</label>
                <input
                  type="password"
                  value={settings.smtp_password}
                  onChange={(e) => setSettings({ ...settings, smtp_password: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <label>{t("settings.fromAddress")}</label>
                <input
                  type="email"
                  value={settings.email_from}
                  placeholder="openfing@example.com"
                  onChange={(e) => setSettings({ ...settings, email_from: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <label>{t("settings.toAddress")}</label>
                <input
                  type="email"
                  value={settings.email_to}
                  placeholder="you@example.com"
                  onChange={(e) => setSettings({ ...settings, email_to: e.target.value })}
                />
              </div>
            </>
          )}
          <div className="setting-row">
            <label>
              {t("settings.webhookNotifications")}
              <span className="setting-hint">{t("settings.webhookHint")}</span>
            </label>
            <input
              type="checkbox"
              checked={settings.webhook_enabled}
              onChange={(e) =>
                setSettings({ ...settings, webhook_enabled: e.target.checked })
              }
            />
          </div>
          {settings.webhook_enabled && (
            <div className="setting-row">
              <label>{t("settings.webhookUrl")}</label>
              <input
                type="url"
                value={settings.webhook_url}
                placeholder="https://hooks.example.com/openfing"
                onChange={(e) => setSettings({ ...settings, webhook_url: e.target.value })}
              />
            </div>
          )}
        </div>

        <div className="setting-group">
          <h3>{t("settings.parentalControls")}</h3>
          <div className="setting-row">
            <label>
              {t("settings.dailyTimeLimit")}
              <span className="setting-hint">{t("settings.dailyTimeLimitHint")}</span>
            </label>
            <input
              type="number"
              value={settings.daily_time_limit_mins}
              onChange={(e) =>
                setSettings({ ...settings, daily_time_limit_mins: parseIntSafe(e.target.value, 0) })
              }
            />
          </div>
        </div>

        <div className="setting-group">
          <h3>{t("settings.storage")}</h3>
          <div className="setting-row">
            <label>{t("settings.dbPath")}</label>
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
