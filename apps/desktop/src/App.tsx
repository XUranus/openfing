import { useEffect } from "react";
import { HashRouter, Routes, Route, NavLink, Navigate, useLocation } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { motion, AnimatePresence } from "framer-motion";
import { ScanProvider } from "./context/ScanContext";
import { I18nProvider, useTranslation, type TranslationKey } from "./i18n";
import { applyTheme } from "./utils/theme";
import GlowBackground from "./components/GlowBackground";
import PageTransition from "./components/PageTransition";
import TitleBar from "./components/TitleBar";
import Dashboard from "./pages/Dashboard";
import Devices from "./pages/Devices";
import DeviceDetail from "./pages/DeviceDetail";
import SpeedTest from "./pages/SpeedTest";
import Security from "./pages/Security";
import ScanHistory from "./pages/History";
import DnsBenchmark from "./pages/DnsBenchmark";
import TraceroutePage from "./pages/TraceroutePage";
import Settings from "./pages/Settings";
import Timeline from "./pages/Timeline";
import Presence from "./pages/Presence";
import Topology from "./pages/Topology";
import ParentalControls from "./pages/ParentalControls";
import IspBenchmark from "./pages/IspBenchmark";
import HealthCheck from "./pages/HealthCheck";
import Insights from "./pages/Insights";
import {
  LayoutDashboard,
  Monitor,
  Gauge,
  Shield,
  History,
  Globe,
  Route as RouteIcon,
  Settings as SettingsIcon,
  Wifi,
  Clock,
  Users,
  Network,
  Baby,
  Building,
  Heart,
  Lightbulb,
} from "lucide-react";

interface NavItem {
  to: string;
  icon: React.ReactNode;
  labelKey: TranslationKey;
}

const navItems: NavItem[] = [
  { to: "/", icon: <LayoutDashboard size={16} />, labelKey: "nav.dashboard" },
  { to: "/devices", icon: <Monitor size={16} />, labelKey: "nav.devices" },
  { to: "/topology", icon: <Network size={16} />, labelKey: "nav.topology" },
  { to: "/presence", icon: <Users size={16} />, labelKey: "nav.presence" },
  { to: "/timeline", icon: <Clock size={16} />, labelKey: "nav.timeline" },
  { to: "/speed", icon: <Gauge size={16} />, labelKey: "nav.speedTest" },
  { to: "/security", icon: <Shield size={16} />, labelKey: "nav.security" },
  { to: "/insights", icon: <Lightbulb size={16} />, labelKey: "nav.insights" },
  { to: "/history", icon: <History size={16} />, labelKey: "nav.history" },
  { to: "/dns", icon: <Globe size={16} />, labelKey: "nav.dns" },
  { to: "/traceroute", icon: <RouteIcon size={16} />, labelKey: "nav.traceroute" },
  { to: "/health", icon: <Heart size={16} />, labelKey: "nav.health" },
  { to: "/parental", icon: <Baby size={16} />, labelKey: "nav.parental" },
  { to: "/isp", icon: <Building size={16} />, labelKey: "nav.isp" },
  { to: "/settings", icon: <SettingsIcon size={16} />, labelKey: "nav.settings" },
];

function Sidebar() {
  const location = useLocation();
  const { t } = useTranslation();

  function isActivePath(to: string): boolean {
    if (to === "/") return location.pathname === "/";
    return location.pathname.startsWith(to);
  }

  return (
    <nav className="sidebar">
      <div className="sidebar-header">
        <Wifi size={20} className="logo-icon" />
        <h1>OpenFing</h1>
      </div>
      <ul className="nav-links">
        {navItems.map((item) => {
          const active = isActivePath(item.to);
          return (
            <li key={item.to} style={{ position: "relative" }}>
              <AnimatePresence>
                {active && (
                  <motion.div
                    layoutId="sidebar-active"
                    className="sidebar-active-pill"
                    transition={{ type: "spring", stiffness: 400, damping: 30 }}
                    initial={false}
                  />
                )}
              </AnimatePresence>
              <NavLink
                to={item.to}
                className={active ? "active" : ""}
                style={{ position: "relative", zIndex: 1 }}
              >
                {item.icon}
                <span>{t(item.labelKey)}</span>
              </NavLink>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}

function App() {
  useEffect(() => {
    invoke<{ theme: string }>("get_settings")
      .then((s) => applyTheme(s.theme))
      .catch(() => applyTheme("dark"));
  }, []);

  return (
    <HashRouter>
      <I18nProvider>
      <ScanProvider>
        <div className="app-layout">
          <TitleBar />
          <div className="app-body">
            <GlowBackground />
            <Sidebar />
            <main className="content">
              <PageTransition>
                <Routes>
                  <Route path="/" element={<Dashboard />} />
                  <Route path="/devices" element={<Devices />} />
                  <Route path="/devices/:ip" element={<DeviceDetail />} />
                  <Route path="/topology" element={<Topology />} />
                  <Route path="/presence" element={<Presence />} />
                  <Route path="/timeline" element={<Timeline />} />
                  <Route path="/speed" element={<SpeedTest />} />
                  <Route path="/security" element={<Security />} />
                  <Route path="/insights" element={<Insights />} />
                  <Route path="/history" element={<ScanHistory />} />
                  <Route path="/dns" element={<DnsBenchmark />} />
                  <Route path="/traceroute" element={<TraceroutePage />} />
                  <Route path="/health" element={<HealthCheck />} />
                  <Route path="/parental" element={<ParentalControls />} />
                  <Route path="/isp" element={<IspBenchmark />} />
                  <Route path="/settings" element={<Settings />} />
                  <Route path="*" element={<Navigate to="/" replace />} />
                </Routes>
              </PageTransition>
            </main>
          </div>
        </div>
      </ScanProvider>
      </I18nProvider>
    </HashRouter>
  );
}

export default App;
