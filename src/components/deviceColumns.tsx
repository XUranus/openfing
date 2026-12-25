import type { Device } from "../types";
import type { Column } from "./GlassTable";
import { DeviceTypeIcon, OsIcon, VendorLogo, hasVendorLogo } from "./icons";
import IpAddress from "./IpAddress";
import { useTranslation, type TranslationKey } from "../i18n";

const DEVICE_TYPE_KEYS: Record<string, TranslationKey> = {
  router: "deviceType.router",
  desktop: "deviceType.desktop",
  laptop: "deviceType.laptop",
  smartphone: "deviceType.smartphone",
  tablet: "deviceType.tablet",
  smarttv: "deviceType.smartTV",
  smart_tv: "deviceType.smartTV",
  "smart tv": "deviceType.smartTV",
  printer: "deviceType.printer",
  iot: "deviceType.iot",
  camera: "deviceType.camera",
  gameconsole: "deviceType.gameConsole",
  game_console: "deviceType.gameConsole",
  "game console": "deviceType.gameConsole",
  server: "deviceType.server",
  networkdevice: "deviceType.networkDevice",
  network_device: "deviceType.networkDevice",
  "network device": "deviceType.networkDevice",
  wearable: "deviceType.wearable",
  speaker: "deviceType.speaker",
  nas: "deviceType.nas",
  unknown: "deviceType.unknown",
};

type TFunction = (key: TranslationKey, params?: Record<string, string | number>) => string;

export function getDeviceTypeLabel(type: string, t: TFunction): string {
  const key = DEVICE_TYPE_KEYS[type.toLowerCase()];
  return key ? t(key) : type;
}

/**
 * Column definitions shared by the Devices page and Dashboard's Recent Devices
 * table so both lists present an identical look and behavior.
 */
export function useDeviceColumns(isAndroid: boolean, netmask?: string | null): Column<Device>[] {
  const { t } = useTranslation();
  const typeLabel = (type: string) => getDeviceTypeLabel(type, t);

  if (isAndroid) {
    return [
      {
        key: "icon", header: "", priority: 1,
        render: (d) => (
          <div className="device-type-cell" title={typeLabel(d.device_type)}>
            <span className="device-icon-sm">
              <DeviceTypeIcon type={d.device_type} size={22} />
            </span>
          </div>
        ),
      },
      {
        key: "name", header: t("table.hostOrIp"), priority: 1,
        render: (d) => {
          const name = d.custom_name || d.hostname || d.device_model;
          return (
            <div className="device-name-cell">
              <div className="device-name-texts">
                {name ? (
                  <>
                    <span className="device-name-text device-title" title={name}>{name}</span>
                    <IpAddress
                      ip={d.ip}
                      netmask={netmask}
                      className="device-subtitle"
                    />
                  </>
                ) : (
                  <IpAddress
                    ip={d.ip}
                    netmask={netmask}
                    className="device-name-text device-title device-ip-fallback"
                  />
                )}
              </div>
              {d.is_openfing_agent && (
                <span
                  className="badge agent"
                  title={d.agent_id ? `OpenFing Agent · ${d.agent_id}` : undefined}
                >
                  {t("devices.openfingAgent")}
                </span>
              )}
              {d.is_gateway && <span className="badge gateway">{t("devices.gateway")}</span>}
            </div>
          );
        },
      },
      {
        key: "vendor", header: "", priority: 1,
        render: (d) => (
          d.vendor && hasVendorLogo(d.vendor) ? (
            <span className="logo-tile vendor-tile" title={d.vendor}>
              <VendorLogo vendor={d.vendor} size={28} />
            </span>
          ) : null
        ),
      },
    ];
  }

  return [
    {
      key: "icon", header: "", width: 58, priority: 1,
      render: (d) => (
        <div className="device-type-cell" title={typeLabel(d.device_type)}>
          <span className="device-icon-sm">
            <DeviceTypeIcon type={d.device_type} size={20} />
          </span>
        </div>
      ),
    },
    {
      key: "name", header: t("table.hostname"), priority: 1,
      render: (d) => {
        const name = d.custom_name || d.device_model || d.hostname;
        return (
          <div className="device-name-cell">
            {name ? (
              <span>{name}</span>
            ) : d.mac ? (
              <span className="mono device-name-mac" title={d.mac}>{d.mac}</span>
            ) : (
              <span className="cell-empty">—</span>
            )}
            {d.is_openfing_agent && (
              <span
                className="badge agent"
                title={d.agent_id ? `OpenFing Agent · ${d.agent_id}` : undefined}
              >
                {t("devices.openfingAgent")}
              </span>
            )}
            {d.is_gateway && <span className="badge gateway">{t("devices.gateway")}</span>}
          </div>
        );
      },
    },
    { key: "ip", header: t("table.ipAddress"), width: 130, priority: 1, render: (d) => <IpAddress ip={d.ip} netmask={netmask} /> },
    { key: "mac", header: t("table.macAddress"), width: 150, priority: 3, render: (d) => d.mac ? <span className="mono">{d.mac}</span> : <span className="cell-empty">—</span> },
    {
      key: "vendor", header: t("table.vendor"), width: 156, priority: 2,
      render: (d) => (
        <div className="vendor-cell">
          {d.vendor && hasVendorLogo(d.vendor) && (
            <span className="logo-tile vendor-tile">
              <VendorLogo vendor={d.vendor} size={20} />
            </span>
          )}
          <span className={`vendor-name ${d.vendor ? "" : "is-empty"}`}>{d.vendor || "—"}</span>
        </div>
      ),
    },
    {
      key: "os", header: "OS", width: 126, priority: 3,
      render: (d) => (
        <div className="os-cell">
          {d.os_guess && (
            <span className="logo-tile os-tile">
              <OsIcon os={d.os_guess} size={20} />
            </span>
          )}
          <span className={`os-name ${d.os_guess ? "" : "is-empty"}`}>{d.os_guess || "—"}</span>
        </div>
      ),
    },
  ];
}
