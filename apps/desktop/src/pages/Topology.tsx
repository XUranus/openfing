import { useState, useRef, useMemo } from "react";
import { useNavigate } from "react-router-dom";
import { Network } from "lucide-react";
import { useScan } from "../context/ScanContext";
import type { Device } from "../types";
import { useTranslation } from "../i18n";

const TYPE_COLORS: Record<string, string> = {
  Router: "#f59e0b",
  Desktop: "#6366f1",
  Laptop: "#818cf8",
  Smartphone: "#22c55e",
  Tablet: "#14b8a6",
  SmartTV: "#ec4899",
  Printer: "#f97316",
  IoT: "#a855f7",
  Camera: "#ef4444",
  GameConsole: "#06b6d4",
  Server: "#e11d48",
  NetworkDevice: "#f59e0b",
  Unknown: "#6b7280",
};

const TYPE_ICONS: Record<string, string> = {
  Router: "🌐",
  Desktop: "🖥️",
  Laptop: "💻",
  Smartphone: "📱",
  Tablet: "📋",
  SmartTV: "📺",
  Printer: "🖨️",
  IoT: "📡",
  Camera: "📷",
  GameConsole: "🎮",
  Server: "🖧",
  NetworkDevice: "🌐",
  Unknown: "❓",
};

interface LayoutNode {
  device: Device;
  x: number;
  y: number;
}

function buildLayout(devices: Device[]): { nodes: LayoutNode[]; gateway: Device | null; rows: number } {
  const gateway = devices.find((d) => d.is_gateway) || null;
  const others = devices.filter((d) => !d.is_gateway);

  const width = 800;
  const nodes: LayoutNode[] = [];

  // Gateway at top center
  if (gateway) {
    nodes.push({ device: gateway, x: width / 2, y: 50 });
  }

  // Other devices in a grid below
  const cols = Math.max(1, Math.ceil(Math.sqrt(others.length)));
  const startX = width / 2 - ((cols - 1) * 120) / 2;
  const startY = gateway ? 180 : 50;

  others.forEach((d, i) => {
    const col = i % cols;
    const row = Math.floor(i / cols);
    nodes.push({
      device: d,
      x: startX + col * 120,
      y: startY + row * 100,
    });
  });

  const rows = Math.ceil(others.length / cols);
  return { nodes, gateway, rows };
}

export default function Topology() {
  const { t } = useTranslation();
  const { devices } = useScan();
  const navigate = useNavigate();
  const svgRef = useRef<SVGSVGElement>(null);
  const [hovered, setHovered] = useState<string | null>(null);

  const { nodes, gateway, rows } = useMemo(() => buildLayout(devices), [devices]);
  const gatewayOffset = gateway ? 180 : 50;
  const svgHeight = Math.max(400, gatewayOffset + rows * 100 + 60);

  // Pre-compute gateway node position for line drawing
  const gwNode = gateway ? nodes.find((nd) => nd.device.ip === gateway.ip) : null;

  return (
    <div className="page">
      <div className="page-header">
        <h2>
          <Network size={18} /> {t("topology.title")}
        </h2>
        <div className="text-secondary">{t("topology.deviceCount", { count: devices.length })}</div>
      </div>

      {devices.length === 0 ? (
        <div className="empty-state">
          <Network size={48} />
          <p>{t("topology.noDevices")}</p>
          <p className="text-secondary">{t("topology.noDevicesHint")}</p>
        </div>
      ) : (
        <div className="topology-container">
          <svg
            ref={svgRef}
            width="100%"
            height={svgHeight}
            viewBox={`0 0 800 ${svgHeight}`}
            className="topology-svg"
          >
            {/* Lines from gateway to each device */}
            {gwNode &&
              nodes
                .filter((nd) => nd.device.ip !== gwNode.device.ip)
                .map((nd) => (
                  <line
                    key={`line-${nd.device.ip}`}
                    x1={gwNode.x}
                    y1={gwNode.y + 24}
                    x2={nd.x}
                    y2={nd.y - 24}
                    stroke="var(--border)"
                    strokeWidth={1.5}
                    strokeDasharray={nd.device.status !== "Online" ? "4,4" : "none"}
                    opacity={nd.device.status === "Online" ? 0.6 : 0.3}
                  />
                ))}

            {/* Device nodes */}
            {nodes.map((nd) => {
              const color = TYPE_COLORS[nd.device.device_type] || TYPE_COLORS.Unknown;
              const icon = TYPE_ICONS[nd.device.device_type] || TYPE_ICONS.Unknown;
              const isHovered = hovered === nd.device.ip;
              const isOnline = nd.device.status === "Online";
              const showGw = nd.device.is_gateway;
              const showOff = !isOnline;

              return (
                <g
                  key={nd.device.ip}
                  transform={`translate(${nd.x}, ${nd.y})`}
                  className="topology-node"
                  onClick={() => navigate(`/devices/${nd.device.ip}`)}
                  onMouseEnter={() => setHovered(nd.device.ip)}
                  onMouseLeave={() => setHovered(null)}
                  style={{ cursor: "pointer" }}
                >
                  {/* Glow effect on hover */}
                  {isHovered && (
                    <circle r={32} fill={color} opacity={0.15} />
                  )}

                  {/* Node circle */}
                  <circle
                    r={24}
                    fill={isOnline ? color : "var(--bg-tertiary)"}
                    stroke={color}
                    strokeWidth={2}
                    opacity={isOnline ? 1 : 0.5}
                  />

                  {/* Icon */}
                  <text
                    textAnchor="middle"
                    dominantBaseline="central"
                    fontSize={16}
                    style={{ pointerEvents: "none" }}
                  >
                    {icon}
                  </text>

                  {/* Label */}
                  <text
                    y={38}
                    textAnchor="middle"
                    fontSize={11}
                    fill="var(--text-primary)"
                    style={{ pointerEvents: "none" }}
                  >
                    {nd.device.hostname || nd.device.ip}
                  </text>

                  {/* IP below hostname */}
                  {nd.device.hostname && (
                    <text
                      y={52}
                      textAnchor="middle"
                      fontSize={9}
                      fill="var(--text-secondary)"
                      style={{ pointerEvents: "none" }}
                    >
                      {nd.device.ip}
                    </text>
                  )}

                  {/* Gateway badge (top-right) */}
                  {showGw && (
                    <g transform="translate(18, -18)">
                      <circle r={8} fill="#f59e0b" />
                      <text
                        textAnchor="middle"
                        dominantBaseline="central"
                        fontSize={8}
                        fill="#000"
                        fontWeight="bold"
                        style={{ pointerEvents: "none" }}
                      >
                        {t("topology.gatewayBadge")}
                      </text>
                    </g>
                  )}

                  {/* Offline indicator (top-left, avoids overlap with GW) */}
                  {showOff && (
                    <g transform={showGw ? "translate(-18, -18)" : "translate(18, -18)"}>
                      <circle r={8} fill="var(--danger)" />
                      <text
                        textAnchor="middle"
                        dominantBaseline="central"
                        fontSize={7}
                        fill="#fff"
                        style={{ pointerEvents: "none" }}
                      >
                        {t("topology.offlineBadge")}
                      </text>
                    </g>
                  )}
                </g>
              );
            })}
          </svg>

          {/* Legend */}
          <div className="topology-legend">
            {Object.entries(TYPE_COLORS)
              .filter(([type]) =>
                devices.some((d) => d.device_type === type)
              )
              .map(([type, color]) => (
                <div key={type} className="legend-item">
                  <div
                    className="legend-dot"
                    style={{ background: color }}
                  />
                  <span>{t(("deviceType." + type.toLowerCase()) as any) || type}</span>
                </div>
              ))}
          </div>
        </div>
      )}
    </div>
  );
}
