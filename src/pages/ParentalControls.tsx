import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Baby, Plus, Trash2, RefreshCw, Clock } from "lucide-react";
import { useScan } from "../context/ScanContext";
import type { ScheduleRule } from "../types";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";
import AdaptiveSelect from "../components/AdaptiveSelect";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

export default function ParentalControls() {
  const { t } = useTranslation();
  const dayDisplay: Record<string, string> = { Mon: t("parental.mon"), Tue: t("parental.tue"), Wed: t("parental.wed"), Thu: t("parental.thu"), Fri: t("parental.fri"), Sat: t("parental.sat"), Sun: t("parental.sun") };
  const { devices } = useScan();
  const [rules, setRules] = useState<ScheduleRule[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showForm, setShowForm] = useState(false);

  // Form state
  const [selectedIp, setSelectedIp] = useState("");
  const [startHour, setStartHour] = useState(22);
  const [endHour, setEndHour] = useState(7);
  const [selectedDays, setSelectedDays] = useState<Set<string>>(
    new Set(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"])
  );

  const loadRules = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const r = await invoke<ScheduleRule[]>("get_schedule_rules");
      setRules(r);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadRules();
  }, [loadRules]);

  async function handleAdd() {
    if (!selectedIp || selectedDays.size === 0) return;
    setError(null);
    try {
      const days = Array.from(selectedDays).join(",");
      await invoke("add_schedule_rule", {
        deviceIp: selectedIp,
        blockStartHour: startHour,
        blockEndHour: endHour,
        daysOfWeek: days,
      });
      setShowForm(false);
      // Reset form state
      setSelectedIp("");
      setStartHour(22);
      setEndHour(7);
      setSelectedDays(new Set(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]));
      loadRules();
    } catch (e) {
      setError(String(e));
    }
  }

  async function handleDelete(id: number) {
    setError(null);
    try {
      await invoke("remove_schedule_rule", { id });
      loadRules();
    } catch (e) {
      setError(String(e));
    }
  }

  function toggleDay(day: string) {
    setSelectedDays((prev) => {
      const next = new Set(prev);
      if (next.has(day)) next.delete(day);
      else next.add(day);
      return next;
    });
  }

  function getDeviceName(ip: string): string {
    const d = devices.find((d) => d.ip === ip);
    return d?.hostname || d?.vendor || ip;
  }

  function formatHour(h: number): string {
    return `${h.toString().padStart(2, "0")}:00`;
  }

  return (
    <PullToRefresh onRefresh={loadRules}>
    <div className="page">
      <div className="page-header">
        <h2>
          <Baby size={18} /> {t("parental.title")}
        </h2>
        <div style={{ display: "flex", gap: 8 }}>
          {!isAndroid && (
            <button className="btn btn-secondary" onClick={loadRules} disabled={loading}>
              <RefreshCw size={16} className={loading ? "spin" : ""} />
              {t("common.refresh")}
            </button>
          )}
          <button className="btn btn-primary" onClick={() => setShowForm(!showForm)}>
            <Plus size={16} /> {t("parental.addRule")}
          </button>
        </div>
      </div>

      {error && <div className="error-banner">{error}</div>}

      <p className="text-secondary" style={{ marginBottom: 16 }}>
        {t("parental.description")}
      </p>

      {showForm && (
        <div className="schedule-form">
          <h3>{t("parental.newRule")}</h3>
          <div className="setting-row">
            <label>{t("parental.device")}</label>
            <AdaptiveSelect
              value={selectedIp}
              onChange={setSelectedIp}
              options={[
                { value: "", label: t("parental.selectDevice") },
                ...devices.map((d) => ({
                  value: d.ip,
                  label: `${d.hostname || d.vendor || d.ip} (${d.ip})`,
                })),
              ]}
            />
          </div>
          <div className="setting-row">
            <label>{t("parental.blockFrom")}</label>
            <AdaptiveSelect
              value={String(startHour)}
              onChange={(val) => setStartHour(parseInt(val, 10))}
              options={Array.from({ length: 24 }, (_, i) => ({
                value: String(i),
                label: formatHour(i),
              }))}
            />
          </div>
          <div className="setting-row">
            <label>{t("parental.blockUntil")}</label>
            <AdaptiveSelect
              value={String(endHour)}
              onChange={(val) => setEndHour(parseInt(val, 10))}
              options={Array.from({ length: 24 }, (_, i) => ({
                value: String(i),
                label: formatHour(i),
              }))}
            />
          </div>
          <div className="setting-row">
            <label>{t("parental.days")}</label>
            <div className="day-picker">
              {DAYS.map((day) => (
                <button
                  key={day}
                  className={`btn btn-sm ${selectedDays.has(day) ? "btn-primary" : "btn-ghost"}`}
                  onClick={() => toggleDay(day)}
                >
                  {dayDisplay[day]}
                </button>
              ))}
            </div>
          </div>
          {selectedDays.size === 0 && (
            <div className="text-secondary" style={{ fontSize: 12, color: "var(--warning)", marginTop: 4 }}>
              {t("parental.selectDayHint")}
            </div>
          )}
          <div style={{ display: "flex", gap: 8, marginTop: 12 }}>
            <button className="btn btn-primary" onClick={handleAdd} disabled={!selectedIp || selectedDays.size === 0}>
              {t("parental.addRule")}
            </button>
            <button className="btn btn-secondary" onClick={() => setShowForm(false)}>
              {t("common.cancel")}
            </button>
          </div>
        </div>
      )}

      {rules.length === 0 && !loading ? (
        <div className="empty-state">
          <Clock size={48} />
          <p>{t("parental.noRules")}</p>
          <p className="text-secondary">{t("parental.noRulesHint")}</p>
        </div>
      ) : (
        <div className="schedule-list">
          {rules.map((rule, i) => (
            <motion.div
              key={rule.id}
              className="schedule-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: i * 0.06, duration: 0.25 }}
            >
              <div className="schedule-info">
                <div className="schedule-device">
                  <strong>{getDeviceName(rule.device_ip)}</strong>
                  <span className="mono text-secondary">{rule.device_ip}</span>
                </div>
                <div className="schedule-time">
                  <Clock size={14} />
                  {formatHour(rule.block_start_hour)} — {formatHour(rule.block_end_hour)}
                </div>
                <div className="schedule-days">
                  {DAYS.map((day) => (
                    <span
                      key={day}
                      className={`day-badge ${rule.days_of_week.includes(day) ? "active" : ""}`}
                    >
                      {dayDisplay[day]}
                    </span>
                  ))}
                </div>
              </div>
              <button
                className="btn btn-sm btn-block"
                onClick={() => handleDelete(rule.id)}
                title={t("parental.deleteRule")}
              >
                <Trash2 size={14} />
              </button>
            </motion.div>
          ))}
        </div>
      )}
    </div>
    </PullToRefresh>
  );
}
