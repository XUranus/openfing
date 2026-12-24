import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Zap, Plus, Trash2, ToggleLeft, ToggleRight, Loader, AlertCircle } from "lucide-react";
import type { AutomationRule, Trigger, Condition, RuleAction } from "../types";
import { useTranslation, type TranslationKey } from "../i18n";
import AdaptiveSelect from "../components/AdaptiveSelect";

const TRIGGER_VALUES = ["NewDevice", "DeviceOffline", "DeviceOnline", "InternetDown", "InternetUp", "PortOpen", "LatencyAbove"] as const;

const TRIGGER_KEYS: Record<string, string> = {
  NewDevice: "automation.triggerNewDevice",
  DeviceOffline: "automation.triggerDeviceOffline",
  DeviceOnline: "automation.triggerDeviceOnline",
  InternetDown: "automation.triggerInternetDown",
  InternetUp: "automation.triggerInternetUp",
  PortOpen: "automation.triggerPortOpen",
  LatencyAbove: "automation.triggerLatencyAbove",
};

const CONDITION_VALUES = ["Always", "DeviceTypeIs", "VendorContains", "NotKnownDevice", "IpInRange"] as const;

const CONDITION_KEYS: Record<string, string> = {
  Always: "automation.conditionAlways",
  DeviceTypeIs: "automation.conditionDeviceTypeIs",
  VendorContains: "automation.conditionVendorContains",
  NotKnownDevice: "automation.conditionNotKnownDevice",
  IpInRange: "automation.conditionIpInRange",
};

const ACTION_VALUES = ["BlockDevice", "SendNotification", "LogEvent", "SendWebhook"] as const;

const ACTION_KEYS: Record<string, string> = {
  BlockDevice: "automation.actionBlockDevice",
  SendNotification: "automation.actionSendNotification",
  LogEvent: "automation.actionLogEvent",
  SendWebhook: "automation.actionSendWebhook",
};

export default function Automation() {
  const { t } = useTranslation();
  const [rules, setRules] = useState<AutomationRule[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showForm, setShowForm] = useState(false);
  const [name, setName] = useState("");
  const [triggerType, setTriggerType] = useState("NewDevice");
  const [conditionType, setConditionType] = useState("Always");
  const [conditionText, setConditionText] = useState("");
  const [actionType, setActionType] = useState("LogEvent");
  const [actionMessage, setActionMessage] = useState("New device {ip} detected");
  const [triggerPort, setTriggerPort] = useState("80");
  const [triggerThreshold, setTriggerThreshold] = useState("100");
  const [ipRangeStart, setIpRangeStart] = useState("192.168.1.1");
  const [ipRangeEnd, setIpRangeEnd] = useState("192.168.1.254");
  const [webhookUrl, setWebhookUrl] = useState("https://");

  const loadRules = useCallback(async () => {
    try {
      const r = await invoke<AutomationRule[]>("get_automation_rules");
      setRules(r);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => { loadRules(); }, [loadRules]);

  async function handleAdd() {
    if (!name.trim()) return;
    setLoading(true);
    try {
      // Build trigger with parameters
      let trigger: Trigger;
      if (triggerType === "PortOpen") {
        const port = parseInt(triggerPort, 10);
        if (isNaN(port) || port < 1 || port > 65535) { setError(t("automation.invalidPort")); setLoading(false); return; }
        trigger = { type: "PortOpen", port };
      } else if (triggerType === "LatencyAbove") {
        const threshold = parseFloat(triggerThreshold);
        if (isNaN(threshold) || threshold <= 0) { setError(t("automation.invalidThreshold")); setLoading(false); return; }
        trigger = { type: "LatencyAbove", threshold_ms: threshold };
      } else {
        trigger = { type: triggerType as Trigger["type"] };
      }

      // Build condition with parameters
      let condition: Condition;
      if (conditionType === "DeviceTypeIs") {
        condition = { type: "DeviceTypeIs", device_type: conditionText };
      } else if (conditionType === "VendorContains") {
        condition = { type: "VendorContains", text: conditionText };
      } else if (conditionType === "IpInRange") {
        condition = { type: "IpInRange", start: ipRangeStart, end: ipRangeEnd };
      } else {
        condition = { type: conditionType as Condition["type"] };
      }

      // Build action with parameters
      let action: RuleAction;
      if (actionType === "SendNotification" || actionType === "LogEvent") {
        action = { type: actionType, message: actionMessage };
      } else if (actionType === "SendWebhook") {
        action = { type: "SendWebhook", url: webhookUrl };
      } else {
        action = { type: actionType as RuleAction["type"] };
      }

      await invoke("add_automation_rule", { name, trigger, condition, action });
      setName(""); setShowForm(false); setConditionText("");
      setTriggerType("NewDevice"); setConditionType("Always"); setActionType("LogEvent"); setActionMessage("New device {ip} detected");
      setTriggerPort("80"); setTriggerThreshold("100");
      setIpRangeStart("192.168.1.1"); setIpRangeEnd("192.168.1.254");
      setWebhookUrl("https://");
      await loadRules();
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function handleToggle(id: number, enabled: boolean) {
    try {
      await invoke("toggle_automation_rule", { id, enabled });
      await loadRules();
    } catch (e) { setError(String(e)); }
  }

  async function handleDelete(id: number) {
    try {
      await invoke("remove_automation_rule", { id });
      await loadRules();
    } catch (e) { setError(String(e)); }
  }

  return (
    <div className="automation-page">
      <header className="page-header">
        <h2><Zap size={18} /> {t("automation.title")}</h2>
        <button className="btn btn-primary" onClick={() => setShowForm(!showForm)}>
          <Plus size={14} /> {showForm ? t("automation.cancel") : t("automation.addRule")}
        </button>
      </header>

      {error && (
        <div className="error-banner">
          <AlertCircle size={14} /><span>{error}</span>
          <button className="error-dismiss" onClick={() => setError(null)}>&times;</button>
        </div>
      )}

      {showForm && (
        <motion.div className="detail-card" initial={{ opacity: 0, y: -10 }} animate={{ opacity: 1, y: 0 }} style={{ marginBottom: "1rem" }}>
          <h3>{t("automation.newRule")}</h3>
          <div style={{ display: "grid", gap: "0.75rem" }}>
            <div className="setting-row">
              <label>{t("automation.name")}</label>
              <input type="text" value={name} onChange={(e) => setName(e.target.value)} placeholder={t("automation.namePlaceholder")} />
            </div>
            <div className="setting-row">
              <label>{t("automation.trigger")}</label>
              <AdaptiveSelect
                value={triggerType}
                onChange={setTriggerType}
                options={TRIGGER_VALUES.map((v) => ({
                  value: v,
                  label: t(TRIGGER_KEYS[v] as TranslationKey),
                }))}
              />
            </div>
            <div className="setting-row">
              <label>{t("automation.condition")}</label>
              <AdaptiveSelect
                value={conditionType}
                onChange={setConditionType}
                options={CONDITION_VALUES.map((v) => ({
                  value: v,
                  label: t(CONDITION_KEYS[v] as TranslationKey),
                }))}
              />
            </div>
            {triggerType === "PortOpen" && (
              <div className="setting-row">
                <label>{t("automation.portNumber")}</label>
                <input type="number" value={triggerPort} onChange={(e) => setTriggerPort(e.target.value)} placeholder="80" min={1} max={65535} />
              </div>
            )}
            {triggerType === "LatencyAbove" && (
              <div className="setting-row">
                <label>{t("automation.latencyThreshold")}</label>
                <input type="number" value={triggerThreshold} onChange={(e) => setTriggerThreshold(e.target.value)} placeholder="100" min={1} step={0.1} />
              </div>
            )}
            {(conditionType === "DeviceTypeIs" || conditionType === "VendorContains") && (
              <div className="setting-row">
                <label>{conditionType === "DeviceTypeIs" ? t("automation.deviceType") : t("automation.vendorText")}</label>
                <input type="text" value={conditionText} onChange={(e) => setConditionText(e.target.value)} placeholder={conditionType === "DeviceTypeIs" ? "e.g. smartphone" : "e.g. Apple"} />
              </div>
            )}
            {conditionType === "IpInRange" && (
              <div className="setting-row" style={{ display: "flex", gap: "0.5rem" }}>
                <div style={{ flex: 1 }}>
                  <label>{t("automation.ipRangeStart")}</label>
                  <input type="text" value={ipRangeStart} onChange={(e) => setIpRangeStart(e.target.value)} placeholder="192.168.1.1" />
                </div>
                <div style={{ flex: 1 }}>
                  <label>{t("automation.ipRangeEnd")}</label>
                  <input type="text" value={ipRangeEnd} onChange={(e) => setIpRangeEnd(e.target.value)} placeholder="192.168.1.254" />
                </div>
              </div>
            )}
            <div className="setting-row">
              <label>{t("automation.action")}</label>
              <AdaptiveSelect
                value={actionType}
                onChange={setActionType}
                options={ACTION_VALUES.map((v) => ({
                  value: v,
                  label: t(ACTION_KEYS[v] as TranslationKey),
                }))}
              />
            </div>
            {(actionType === "SendNotification" || actionType === "LogEvent") && (
              <div className="setting-row">
                <label>{t("automation.messageTemplate")}</label>
                <input type="text" value={actionMessage} onChange={(e) => setActionMessage(e.target.value)} placeholder="Use {ip}, {mac}, {hostname}" />
              </div>
            )}
            {actionType === "SendWebhook" && (
              <div className="setting-row">
                <label>{t("automation.webhookUrl")}</label>
                <input type="url" value={webhookUrl} onChange={(e) => setWebhookUrl(e.target.value)} placeholder="https://example.com/webhook" />
              </div>
            )}
            <button className="btn btn-primary" onClick={handleAdd} disabled={loading || !name.trim()}>
              {loading ? <Loader size={14} className="spin" /> : <Plus size={14} />} {t("automation.createRule")}
            </button>
          </div>
        </motion.div>
      )}

      {rules.length === 0 && !showForm ? (
        <div className="empty-state"><Zap size={40} /><p>{t("automation.empty")}</p></div>
      ) : (
        <div className="rules-list">
          {rules.map((rule, i) => (
            <motion.div
              key={rule.id}
              className="detail-card"
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: i * 0.05 }}
              style={{ opacity: rule.enabled ? 1 : 0.5 }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <div>
                  <strong>{rule.name}</strong>
                  <div style={{ fontSize: "0.75rem", opacity: 0.6, marginTop: 4 }}>
                    <span className="badge">{rule.trigger.type}</span>
                    <span style={{ margin: "0 4px" }}>&rarr;</span>
                    <span className="badge">{rule.condition.type}</span>
                    <span style={{ margin: "0 4px" }}>&rarr;</span>
                    <span className="badge">{rule.action.type}</span>
                  </div>
                </div>
                <div style={{ display: "flex", gap: 8 }}>
                  <button className="btn-icon" onClick={() => handleToggle(rule.id, !rule.enabled)} title={rule.enabled ? t("automation.disable") : t("automation.enable")}>
                    {rule.enabled ? <ToggleRight size={20} color="var(--success)" /> : <ToggleLeft size={20} />}
                  </button>
                  <button className="btn-icon" onClick={() => handleDelete(rule.id)} title={t("automation.delete")}>
                    <Trash2 size={16} color="var(--danger)" />
                  </button>
                </div>
              </div>
            </motion.div>
          ))}
        </div>
      )}
    </div>
  );
}
