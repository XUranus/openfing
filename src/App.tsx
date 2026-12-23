import { lazy, Suspense, useEffect, useState } from "react";
import { HashRouter, Routes, Route, NavLink, Navigate, useLocation } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { motion, AnimatePresence } from "framer-motion";
import { ScanProvider } from "./context/ScanContext";
import { I18nProvider, useTranslation, type TranslationKey } from "./i18n";
import { applyTheme } from "./utils/theme";
import GlowBackground from "./components/GlowBackground";
import PageTransition from "./components/PageTransition";
import TitleBar from "./components/TitleBar";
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
  Ellipsis,
  X,
  Zap,
  WifiOff,
  Activity,
} from "lucide-react";

/* Lazy-loaded pages — only downloaded when the route is visited */
const Dashboard      = lazy(() => import("./pages/Dashboard"));
const Devices        = lazy(() => import("./pages/Devices"));
const DeviceDetail   = lazy(() => import("./pages/DeviceDetail"));
const SpeedTest      = lazy(() => import("./pages/SpeedTest"));
const Security       = lazy(() => import("./pages/Security"));
const ScanHistory    = lazy(() => import("./pages/History"));
const DnsBenchmark   = lazy(() => import("./pages/DnsBenchmark"));
const TraceroutePage = lazy(() => import("./pages/TraceroutePage"));
const Settings       = lazy(() => import("./pages/Settings"));
const Timeline       = lazy(() => import("./pages/Timeline"));
const Presence       = lazy(() => import("./pages/Presence"));
const Topology       = lazy(() => import("./pages/Topology"));
const ParentalControls = lazy(() => import("./pages/ParentalControls"));
const IspBenchmark   = lazy(() => import("./pages/IspBenchmark"));
const HealthCheck    = lazy(() => import("./pages/HealthCheck"));
const Insights       = lazy(() => import("./pages/Insights"));
const WifiAnalysis   = lazy(() => import("./pages/WifiAnalysis"));
const Automation     = lazy(() => import("./pages/Automation"));
const DeviceHistory  = lazy(() => import("./pages/DeviceHistory"));
const Outages        = lazy(() => import("./pages/Outages"));
const Bandwidth      = lazy(() => import("./pages/Bandwidth"));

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
  { to: "/outages", icon: <WifiOff size={16} />, labelKey: "nav.outages" },
  { to: "/parental", icon: <Baby size={16} />, labelKey: "nav.parental" },
  { to: "/isp", icon: <Building size={16} />, labelKey: "nav.isp" },
  { to: "/wifi", icon: <Wifi size={16} />, labelKey: "nav.wifi" },
  { to: "/bandwidth", icon: <Activity size={16} />, labelKey: "nav.bandwidth" },
  { to: "/automation", icon: <Zap size={16} />, labelKey: "nav.automation" },
  { to: "/settings", icon: <SettingsIcon size={16} />, labelKey: "nav.settings" },
];

/* Primary items shown in bottom nav (5 items) */
const bottomNavItems: NavItem[] = ["/", "/devices", "/speed", "/security", "/settings"]
  .map((to) => navItems.find((item) => item.to === to)!);

/* Items shown in the "More" sheet (remaining 10) */
const moreItems: NavItem[] = navItems.filter(
  (item) => !bottomNavItems.some((b) => b.to === item.to)
);

/* Minimal spinner for Suspense fallback */
function PageLoader() {
  return (
    <div style={{
      display: "flex",
      alignItems: "center",
      justifyContent: "center",
      height: "100%",
      minHeight: 200,
      opacity: 0.6,
    }}>
      <div className="spinner" />
    </div>
  );
}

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
        <svg width={22} height={22} viewBox="0 0 512 512" fill="none" className="logo-icon" style={{ borderRadius: 6 }}>
          <defs>
            <linearGradient id="sidebar-bg" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stopColor="#38bdf8"/>
              <stop offset="100%" stopColor="#3b82f6"/>
            </linearGradient>
            <radialGradient id="sidebar-r1" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="#fff" stopOpacity="0.9"/>
              <stop offset="100%" stopColor="#fff" stopOpacity="0"/>
            </radialGradient>
            <radialGradient id="sidebar-r2" cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="#fff" stopOpacity="0"/>
              <stop offset="40%" stopColor="#fff" stopOpacity="0.5"/>
              <stop offset="100%" stopColor="#fff" stopOpacity="0"/>
            </radialGradient>
          </defs>
          <rect width="512" height="512" rx="108" fill="url(#sidebar-bg)"/>
          <circle cx="256" cy="256" r="150" fill="url(#sidebar-r2)"/>
          <circle cx="256" cy="256" r="80" fill="url(#sidebar-r1)"/>
          <circle cx="256" cy="256" r="24" fill="#fff"/>
        </svg>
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

function BottomNav() {
  const location = useLocation();
  const { t } = useTranslation();
  const [showMore, setShowMore] = useState(false);

  function isActivePath(to: string): boolean {
    if (to === "/") return location.pathname === "/";
    return location.pathname.startsWith(to);
  }

  /* Close sheet on route change */
  useEffect(() => {
    setShowMore(false);
  }, [location.pathname]);

  const isMoreActive = moreItems.some((item) => isActivePath(item.to));

  return (
    <>
      <nav className="bottom-nav">
        {bottomNavItems.map((item) => {
          const active = isActivePath(item.to);
          return (
            <NavLink key={item.to} to={item.to} className={`bottom-nav-item ${active ? "active" : ""}`}>
              {item.icon}
              <span>{t(item.labelKey)}</span>
            </NavLink>
          );
        })}
        <button
          className={`bottom-nav-more ${isMoreActive ? "active" : ""}`}
          onClick={() => setShowMore(true)}
        >
          <Ellipsis size={20} />
          <span>{t("nav.more")}</span>
        </button>
      </nav>

      <AnimatePresence>
        {showMore && (
          <motion.div
            className="more-sheet-overlay"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.2 }}
            onClick={() => setShowMore(false)}
          >
            <motion.div
              className="more-sheet"
              initial={{ y: "100%" }}
              animate={{ y: 0 }}
              exit={{ y: "100%" }}
              transition={{ type: "spring", stiffness: 400, damping: 35 }}
              onClick={(e) => e.stopPropagation()}
            >
              <div className="more-sheet-header">
                <h3>{t("nav.more") || "More"}</h3>
                <button className="more-sheet-close" onClick={() => setShowMore(false)}>
                  <X size={18} />
                </button>
              </div>
              <div className="more-sheet-grid">
                {moreItems.map((item) => {
                  const active = isActivePath(item.to);
                  return (
                    <NavLink
                      key={item.to}
                      to={item.to}
                      className={`more-sheet-item ${active ? "active" : ""}`}
                    >
                      {item.icon}
                      <span>{t(item.labelKey)}</span>
                    </NavLink>
                  );
                })}
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}

function AppRoutes() {
  return (
    <Suspense fallback={<PageLoader />}>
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
        <Route path="/outages" element={<Outages />} />
        <Route path="/bandwidth" element={<Bandwidth />} />
        <Route path="/parental" element={<ParentalControls />} />
        <Route path="/isp" element={<IspBenchmark />} />
        <Route path="/wifi" element={<WifiAnalysis />} />
        <Route path="/automation" element={<Automation />} />
        <Route path="/devices/:ip/history" element={<DeviceHistory />} />
        <Route path="/settings" element={<Settings />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </Suspense>
  );
}

function App() {
  const [ready, setReady] = useState(false);

  useEffect(() => {
    // Load theme, then reveal the app
    invoke<{ theme: string }>("get_settings")
      .then((s) => applyTheme(s.theme))
      .catch(() => applyTheme("dark"))
      .finally(() => setReady(true));
  }, []);

  // Hide the HTML splash screen once React is ready
  useEffect(() => {
    if (ready) {
      document.getElementById("splash")?.remove();
    }
  }, [ready]);

  if (!ready) return null; // keep the HTML splash visible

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
                <AppRoutes />
              </PageTransition>
            </main>
          </div>
          <BottomNav />
        </div>
      </ScanProvider>
      </I18nProvider>
    </HashRouter>
  );
}

export default App;
