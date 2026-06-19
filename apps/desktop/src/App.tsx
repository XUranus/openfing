import { HashRouter, Routes, Route, NavLink } from "react-router-dom";
import { ScanProvider } from "./context/ScanContext";
import Dashboard from "./pages/Dashboard";
import Devices from "./pages/Devices";
import DeviceDetail from "./pages/DeviceDetail";
import SpeedTest from "./pages/SpeedTest";
import Settings from "./pages/Settings";
import {
  LayoutDashboard,
  Monitor,
  Gauge,
  Settings as SettingsIcon,
  Wifi,
} from "lucide-react";

function App() {
  return (
    <HashRouter>
      <ScanProvider>
        <div className="app">
          <nav className="sidebar">
            <div className="sidebar-header">
              <Wifi size={28} className="logo-icon" />
              <h1>OpenFing</h1>
            </div>
            <ul className="nav-links">
              <li>
                <NavLink to="/" className={({ isActive }) => isActive ? "active" : ""}>
                  <LayoutDashboard size={20} />
                  <span>Dashboard</span>
                </NavLink>
              </li>
              <li>
                <NavLink to="/devices" className={({ isActive }) => isActive ? "active" : ""}>
                  <Monitor size={20} />
                  <span>Devices</span>
                </NavLink>
              </li>
              <li>
                <NavLink to="/speed" className={({ isActive }) => isActive ? "active" : ""}>
                  <Gauge size={20} />
                  <span>Speed Test</span>
                </NavLink>
              </li>
              <li>
                <NavLink to="/settings" className={({ isActive }) => isActive ? "active" : ""}>
                  <SettingsIcon size={20} />
                  <span>Settings</span>
                </NavLink>
              </li>
            </ul>
          </nav>
          <main className="content">
            <Routes>
              <Route path="/" element={<Dashboard />} />
              <Route path="/devices" element={<Devices />} />
              <Route path="/devices/:ip" element={<DeviceDetail />} />
              <Route path="/speed" element={<SpeedTest />} />
              <Route path="/settings" element={<Settings />} />
            </Routes>
          </main>
        </div>
      </ScanProvider>
    </HashRouter>
  );
}

export default App;
