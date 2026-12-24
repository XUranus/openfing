import { useState, useRef, useMemo, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { Network } from "lucide-react";
import { useScan } from "../context/ScanContext";
import type { Device } from "../types";
import { useTranslation } from "../i18n";
import { DeviceTypeIcon } from "../components/icons";
import { isAndroid } from "../utils/platform";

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

interface LayoutNode {
  device: Device;
  x: number;
  y: number;
}

function buildLayout(
  devices: Device[],
  width: number,
  compact: boolean,
): { nodes: LayoutNode[]; gateway: Device | null; rows: number; svgHeight: number } {
  const gateway = devices.find((d) => d.is_gateway) || null;
  const others = devices.filter((d) => !d.is_gateway);

  const nodeRadius = compact ? 34 : 24;
  // Phones get tighter columns so 3 nodes fit across; tablets/foldables expand.
  const spacingX = compact ? (width < 440 ? 100 : 122) : 120;
  const spacingY = compact ? 126 : 100;
  const topPadding = compact ? 48 : 50;
  const usableWidth = Math.max(compact ? 240 : 480, width);
  const cols = Math.max(1, Math.floor(usableWidth / spacingX));
  const nodes: LayoutNode[] = [];

  if (gateway) {
    nodes.push({ device: gateway, x: width / 2, y: topPadding });
  }

  const startY = gateway ? topPadding + spacingY : topPadding;
  const visibleCols = Math.min(cols, Math.max(1, others.length));
  const startX = width / 2 - ((visibleCols - 1) * spacingX) / 2;

  others.forEach((d, i) => {
    const col = i % cols;
    const row = Math.floor(i / cols);
    nodes.push({
      device: d,
      x: startX + col * spacingX,
      y: startY + row * spacingY,
    });
  });

  const rows = others.length > 0 ? Math.ceil(others.length / cols) : 0;
  const bottom = others.length > 0 ? startY + (rows - 1) * spacingY : topPadding;
  const svgHeight = Math.max(compact ? 320 : 400, bottom + nodeRadius + (compact ? 56 : 50));
  return { nodes, gateway, rows, svgHeight };
}

export default function Topology() {
  const { t } = useTranslation();
  const { devices } = useScan();
  const navigate = useNavigate();
  const svgRef = useRef<SVGSVGElement>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const [hovered, setHovered] = useState<string | null>(null);
  const [layoutWidth, setLayoutWidth] = useState(800);

  const compact = isAndroid;
  const nodeRadius = compact ? 34 : 24;
  const iconSize = compact ? 40 : 20;
  const labelChars = compact ? 15 : 18;

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const update = () => {
      // Container has 18px horizontal padding on each side.
      const width = Math.max(260, el.clientWidth - 38);
      setLayoutWidth(width);
    };
    update();
    if (typeof ResizeObserver !== "undefined") {
      const observer = new ResizeObserver(update);
      observer.observe(el);
      return () => observer.disconnect();
    }
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, [devices.length > 0]);

  const { nodes, gateway, svgHeight } = useMemo(
    () => buildLayout(devices, layoutWidth, compact),
    [devices, layoutWidth, compact],
  );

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
        <div className="topology-container" ref={containerRef}>
          <svg
            ref={svgRef}
            width="100%"
            height={svgHeight}
            viewBox={`0 0 ${layoutWidth} ${svgHeight}`}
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
                    y1={gwNode.y + nodeRadius}
                    x2={nd.x}
                    y2={nd.y - nodeRadius}
                    stroke="var(--border)"
                    strokeWidth={1.5}
                    strokeDasharray={nd.device.status !== "online" ? "4,4" : "none"}
                    opacity={nd.device.status === "online" ? 0.6 : 0.3}
                  />
                ))}

            {/* Device nodes */}
            {nodes.map((nd) => {
              const color = TYPE_COLORS[nd.device.device_type] || TYPE_COLORS.Unknown;
              const isHovered = hovered === nd.device.ip;
              const isOnline = nd.device.status === "online";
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
                    <circle r={nodeRadius + 8} fill={color} opacity={0.15} />
                  )}

                  {/* Node circle */}
                  <circle
                    r={nodeRadius}
                    fill={isOnline ? color : "var(--bg-tertiary)"}
                    stroke={color}
                    strokeWidth={2}
                    opacity={isOnline ? 1 : 0.5}
                  />

                  {/* Flat icon (theme-aware, no emoji) */}
                  <g
                    transform={`translate(${-iconSize / 2}, ${-iconSize / 2})`}
                    className="topology-node-icon"
                    style={{ color: isOnline ? "#ffffff" : "var(--text-secondary)" }}
                  >
                    <DeviceTypeIcon type={nd.device.device_type} size={iconSize} />
                  </g>

                  {/* Label */}
                  <text
                    y={nodeRadius + 16}
                    textAnchor="middle"
                    fontSize={11}
                    fill="var(--text-primary)"
                    style={{ pointerEvents: "none" }}
                  >
                    {(() => {
                      const raw = nd.device.hostname || nd.device.ip;
                      return raw.length > labelChars ? `${raw.slice(0, labelChars - 1)}…` : raw;
                    })()}
                  </text>

                  {/* IP below hostname */}
                  {nd.device.hostname && (
                    <text
                      y={nodeRadius + 30}
                      textAnchor="middle"
                      fontSize={compact ? 10 : 9}
                      fill="var(--text-secondary)"
                      style={{ pointerEvents: "none" }}
                    >
                      {nd.device.ip}
                    </text>
                  )}

                  {/* Gateway badge (top-right) */}
                  {showGw && (
                    <g transform={`translate(${nodeRadius - 4}, ${-nodeRadius + 4})`}>
                      <circle r={compact ? 11 : 8} fill="#f59e0b" />
                      <text
                        textAnchor="middle"
                        dominantBaseline="central"
                        fontSize={compact ? 8 : 8}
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
                    <g
                      transform={
                        showGw
                          ? `translate(${-nodeRadius + 4}, ${-nodeRadius + 4})`
                          : `translate(${nodeRadius - 4}, ${-nodeRadius + 4})`
                      }
                    >
                      <circle r={compact ? 11 : 8} fill="var(--danger)" />
                      <text
                        textAnchor="middle"
                        dominantBaseline="central"
                        fontSize={compact ? 8 : 7}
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
