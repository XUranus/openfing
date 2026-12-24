import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import { Shield, ShieldAlert, ShieldCheck, AlertTriangle, Info, Router, Camera, Eye, CheckCircle2, XCircle } from "lucide-react";
import type { SecurityFinding, RouterVulnFinding, CameraFinding, PrivacyFinding, RouterSecurityScore } from "../types";
import { useTranslation } from "../i18n";
import PullToRefresh from "../components/PullToRefresh";
import { isAndroid } from "../utils/platform";
import {
  localizeSecurityFinding,
  localizeRouterVuln,
  localizeRouterCheck,
  localizeCameraFinding,
  localizePrivacyFinding,
} from "../i18n/backendText";

type DeviceFindings = [string, SecurityFinding[]];
type RouterFindings = [string, RouterVulnFinding[]];

function SeverityBadge({ severity }: { severity: string }) {
  const { t, locale } = useTranslation();
  const cls = severity.toLowerCase();
  let label = severity;
  if (locale !== "en") {
    if (cls === "critical") label = t("security.critical");
    else if (cls === "high") label = t("security.high");
    else if (cls === "medium") label = t("security.medium");
    else if (cls === "low") label = t("security.low");
  }
  return <span className={`severity-badge severity-${cls}`}>{label}</span>;
}

function SeverityIcon({ severity }: { severity: string }) {
  switch (severity) {
    case "Critical":
    case "High":
      return <ShieldAlert size={16} className={`severity-icon severity-${severity.toLowerCase()}`} />;
    case "Medium":
      return <AlertTriangle size={16} className="severity-icon severity-medium" />;
    default:
      return <Info size={16} className="severity-icon severity-low" />;
  }
}

export default function Security() {
  const { t, locale } = useTranslation();
  const [findings, setFindings] = useState<DeviceFindings[]>([]);
  const [routerVulns, setRouterVulns] = useState<RouterFindings[]>([]);
  const [cameraFindings, setCameraFindings] = useState<CameraFinding[]>([]);
  const [privacyFindings, setPrivacyFindings] = useState<PrivacyFinding[]>([]);
  const [routerScores, setRouterScores] = useState<[string, RouterSecurityScore][]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadFindings = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [secResult, routerResult, cameraResult, privacyResult, scoreResult] = await Promise.all([
        invoke<DeviceFindings[]>("get_security_findings"),
        invoke<RouterFindings[]>("get_router_vulns"),
        invoke<CameraFinding[]>("get_camera_findings"),
        invoke<PrivacyFinding[]>("get_privacy_findings"),
        invoke<[string, RouterSecurityScore][]>("get_router_security_scores").catch((e) => { console.warn("Router scores unavailable:", e); return [] as [string, RouterSecurityScore][]; }),
      ]);
      setFindings(
        secResult.map(([ip, list]) => [ip, list.map((f) => localizeSecurityFinding(f, locale))] as DeviceFindings)
      );
      setRouterVulns(
        routerResult.map(([ip, list]) => [ip, list.map((v) => localizeRouterVuln(v, locale))] as RouterFindings)
      );
      setCameraFindings(cameraResult.map((f) => localizeCameraFinding(f, locale)));
      setPrivacyFindings(privacyResult.map((f) => localizePrivacyFinding(f, locale)));
      setRouterScores(
        scoreResult.map(([ip, s]) => [
          ip,
          { ...s, checks: s.checks.map((c) => localizeRouterCheck(c, locale)) },
        ] as [string, RouterSecurityScore])
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [locale]);

  useEffect(() => {
    loadFindings();
  }, [loadFindings]);

  const totalFindings = findings.reduce((sum, [, f]) => sum + f.length, 0)
    + routerVulns.reduce((sum, [, f]) => sum + f.length, 0)
    + cameraFindings.length;
  const criticalCount = findings.reduce(
    (sum, [, f]) => sum + f.filter((x) => x.severity === "Critical").length,
    0
  ) + routerVulns.reduce(
    (sum, [, f]) => sum + f.filter((x) => x.severity === "Critical").length,
    0
  );
  const highCount = findings.reduce(
    (sum, [, f]) => sum + f.filter((x) => x.severity === "High").length,
    0
  ) + routerVulns.reduce(
    (sum, [, f]) => sum + f.filter((x) => x.severity === "High").length,
    0
  );
  const affectedDevices = findings.length + routerVulns.length + cameraFindings.length;

  return (
    <PullToRefresh onRefresh={loadFindings}>
    <div className="page">
      <div className="page-header">
        <h2>
          <Shield size={18} /> {t("security.title")}
        </h2>
        {!isAndroid && (
          <button className="btn btn-secondary" onClick={loadFindings} disabled={loading}>
            {loading ? t("common.scanning") : t("common.refresh")}
          </button>
        )}
      </div>

      {error && (
        <div className="error-banner">
          <AlertTriangle size={16} />
          <span>{error}</span>
        </div>
      )}

      {totalFindings === 0 && !loading && !error && (
        <div className="empty-state">
          <ShieldCheck size={48} />
          <h3>{t("security.noIssues")}</h3>
          <p>{t("security.noIssuesHint")}</p>
        </div>
      )}

      {totalFindings > 0 && (
        <>
          <div className="stats-grid">
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0 }}
            >
              <div className="kpi-icon"><Shield size={16} /></div>
              <div className="kpi-body">
                <span className="kpi-value">{totalFindings}</span>
                <span className="kpi-label">{t("security.totalFindings")}</span>
              </div>
            </motion.div>
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.06 }}
            >
              <div className="kpi-icon"><ShieldAlert size={16} style={{ color: "var(--danger)" }} /></div>
              <div className="kpi-body">
                <span className="kpi-value stat-danger">{criticalCount}</span>
                <span className="kpi-label">{t("security.critical")}</span>
              </div>
            </motion.div>
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.12 }}
            >
              <div className="kpi-icon"><AlertTriangle size={16} style={{ color: "var(--warning)" }} /></div>
              <div className="kpi-body">
                <span className="kpi-value stat-warning">{highCount}</span>
                <span className="kpi-label">{t("security.high")}</span>
              </div>
            </motion.div>
            <motion.div
              className="kpi-card"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: 0.18 }}
            >
              <div className="kpi-icon"><Shield size={16} /></div>
              <div className="kpi-body">
                <span className="kpi-value">{affectedDevices}</span>
                <span className="kpi-label">{t("security.affectedDevices")}</span>
              </div>
            </motion.div>
          </div>

          <div className="security-list">
            {findings.map(([ip, deviceFindings], idx) => (
              <motion.div
                key={ip}
                className="security-device-card"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: idx * 0.06 }}
              >
                <div className="security-device-header">
                  <Shield size={18} />
                  <strong>{ip}</strong>
                  <span className="badge">{t("security.findingCount", { count: deviceFindings.length })}</span>
                </div>
                <div className="security-findings">
                  {deviceFindings.map((f, i) => (
                    <div key={i} className="security-finding">
                      <div className="finding-header">
                        <SeverityIcon severity={f.severity} />
                        <SeverityBadge severity={f.severity} />
                        <span className="finding-title">{f.title}</span>
                        {f.port !== null && (
                          <span className="finding-port">:{f.port}</span>
                        )}
                      </div>
                      <p className="finding-desc">{f.description}</p>
                      <p className="finding-rec">
                        <strong>{t("security.recommendation")}</strong> {f.recommendation}
                      </p>
                    </div>
                  ))}
                </div>
              </motion.div>
            ))}
          </div>
        </>
      )}

      {/* Router Vulnerabilities */}
      {routerVulns.length > 0 && (
        <>
          <h3 style={{ margin: "20px 0 12px", display: "flex", alignItems: "center", gap: 8 }}>
            <Router size={16} /> {t("security.routerVulns")}
          </h3>
          <div className="security-list">
            {routerVulns.map(([ip, vulns], idx) => (
              <motion.div
                key={ip}
                className="security-device-card"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: idx * 0.06 }}
              >
                <div className="security-device-header">
                  <Router size={16} />
                  <strong>{ip} ({t("security.gateway")})</strong>
                  <span className="badge">{t("security.issueCount", { count: vulns.length })}</span>
                </div>
                <div className="security-findings">
                  {vulns.map((v, i) => (
                    <div key={i} className="security-finding">
                      <div className="finding-header">
                        <SeverityIcon severity={v.severity} />
                        <SeverityBadge severity={v.severity} />
                        <span className="finding-title">{v.title}</span>
                      </div>
                      <p className="finding-desc">{v.description}</p>
                      <p className="finding-rec">
                        <strong>{t("security.recommendation")}</strong> {v.recommendation}
                      </p>
                    </div>
                  ))}
                </div>
              </motion.div>
            ))}
          </div>
        </>
      )}

      {/* Router Security Scores */}
      {routerScores.length > 0 && (
        <>
          <h3 style={{ margin: "20px 0 12px", display: "flex", alignItems: "center", gap: 8 }}>
            <Shield size={16} /> {t("security.routerSecurityScore")}
          </h3>
          <div className="security-list">
            {routerScores.map(([ip, scoreData], idx) => {
              const gradeColor = scoreData.score >= 80 ? "var(--success)" : scoreData.score >= 60 ? "var(--warning)" : "var(--danger)";
              return (
                <motion.div
                  key={ip}
                  className="security-device-card"
                  initial={{ opacity: 0, y: 12 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ delay: idx * 0.06 }}
                >
                  <div className="security-device-header">
                    <Shield size={16} />
                    <strong>{ip}</strong>
                    <span className="badge" style={{ background: gradeColor, color: "#fff", fontSize: "1rem", padding: "4px 12px" }}>
                      {t("security.grade")}: {scoreData.grade} ({scoreData.score}/100)
                    </span>
                    {scoreData.critical_count > 0 && (
                      <span className="badge" style={{ background: "var(--danger)", color: "#fff" }}>
                        {scoreData.critical_count} {t("security.critical")}
                      </span>
                    )}
                  </div>
                  <div className="security-findings" style={{ marginTop: 8 }}>
                    {scoreData.checks.map((check, i) => (
                      <div key={i} className="security-finding" style={{ display: "flex", alignItems: "center", gap: 8, padding: "6px 0" }}>
                        {check.passed
                          ? <CheckCircle2 size={16} style={{ color: "var(--success)", flexShrink: 0 }} />
                          : <XCircle size={16} style={{ color: "var(--danger)", flexShrink: 0 }} />}
                        <div>
                          <span className="finding-title" style={{ fontWeight: check.passed ? 400 : 600 }}>{check.name}</span>
                          <p className="finding-desc" style={{ margin: 0, fontSize: "0.8rem", opacity: 0.7 }}>{check.description}</p>
                        </div>
                      </div>
                    ))}
                  </div>
                </motion.div>
              );
            })}
          </div>
        </>
      )}

      {/* Hidden Cameras */}
      {cameraFindings.length > 0 && (
        <>
          <h3 style={{ margin: "20px 0 12px", display: "flex", alignItems: "center", gap: 8 }}>
            <Camera size={16} /> {t("security.hiddenCameras")}
          </h3>
          <div className="security-list">
            {cameraFindings.map((cam, idx) => (
              <motion.div
                key={cam.ip}
                className="security-device-card camera-finding"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: idx * 0.06 }}
              >
                <div className="security-device-header">
                  <Camera size={16} style={{ color: "var(--danger)" }} />
                  <strong>{cam.hostname || cam.ip}</strong>
                  {cam.vendor && <span className="badge">{cam.vendor}</span>}
                  {cam.mac && <span className="badge badge-outline">{cam.mac}</span>}
                </div>
                <div className="security-findings">
                  <div className="security-finding">
                    <div className="finding-header">
                      <AlertTriangle size={16} className="severity-icon severity-high" />
                      <span className="finding-title">{t("security.surveillanceDevice")}</span>
                    </div>
                    <div className="camera-reasons">
                      {cam.reasons.map((reason, i) => (
                        <div key={i} className="camera-reason">
                          <AlertTriangle size={14} className="camera-reason-icon" style={{ color: "var(--warning)", flexShrink: 0 }} />
                          {reason}
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              </motion.div>
            ))}
          </div>
        </>
      )}

      {/* Privacy Findings */}
      {privacyFindings.length > 0 && (
        <>
          <h3 style={{ margin: "20px 0 12px", display: "flex", alignItems: "center", gap: 8 }}>
            <Eye size={16} /> {t("security.privacyScan")}
          </h3>
          <div className="security-list">
            {privacyFindings.map((finding, idx) => (
              <motion.div
                key={idx}
                className="security-device-card"
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: idx * 0.06 }}
              >
                <div className="security-device-header">
                  <Eye size={16} style={{ color: finding.severity === "High" ? "var(--danger)" : "var(--warning)" }} />
                  <strong>{finding.title}</strong>
                  <SeverityBadge severity={finding.severity} />
                  <span className="badge badge-outline">{finding.category}</span>
                </div>
                <div className="security-findings">
                  <div className="security-finding">
                    <p className="finding-desc">{finding.description}</p>
                  </div>
                </div>
              </motion.div>
            ))}
          </div>
        </>
      )}
    </div>
    </PullToRefresh>
  );
}
