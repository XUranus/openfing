import React from "react";
import {
  Router, Monitor, Laptop, Smartphone, Tv, Printer, Camera, Gamepad2,
  Server, Cpu, HelpCircle, Tablet,
  Wifi, MonitorSmartphone, Globe, Network, Cable, Radio,
  Watch, Speaker, HardDrive,
} from "lucide-react";
import type { InterfaceType } from "../types";
import {
  siApple, siSamsung, siXiaomi, siHuawei, siVivo, siRaspberrypi, siGoogle,
  siSony, siLg, siTplink, siCisco, siNetgear, siUbiquiti, siAsus, siLenovo,
  siDell, siHp, siIntel, siOneplus, siOppo, siHonor, siMotorola, siNokia,
  siMikrotik, siSynology, siQnap, siEspressif, siArduino, siSonos, siRoku,
  siEpson, siPlaystation, siBroadcom, siQualcomm, siMediatek, siNvidia,
  siAmd, siAcer, siMsi, siRazer, siSteam, siValve, siTesla, siBosch,
  siSiemens, siRing, siWyze, siDji,
  siPanasonic, siMeizu, siShelly, siPhilipshue, siImou,
  siLinux, siUbuntu, siDebian, siArchlinux, siFedora, siAndroid, siIos,
  type SimpleIcon,
} from "simple-icons";
import { COLOR_VENDOR_LOGOS, IMAGE_VENDOR_LOGOS } from "./vendorBrandData";

/* ───────────────────────── Device Type Icon ───────────────────────── */

interface IconProps {
  type: string;
  size?: number;
  className?: string;
}

export function DeviceTypeIcon({ type, size = 16, className }: IconProps) {
  const t = type.toLowerCase();
  const props = { size, className };
  switch (t) {
    case "router":
    case "networkdevice":
    case "network device":
    case "network_device":
      return <Router {...props} />;
    case "desktop":
      return <Monitor {...props} />;
    case "laptop":
      return <Laptop {...props} />;
    case "smartphone":
      return <Smartphone {...props} />;
    case "tablet":
      return <Tablet {...props} />;
    case "smarttv":
    case "smart tv":
    case "smart_tv":
      return <Tv {...props} />;
    case "printer":
      return <Printer {...props} />;
    case "camera":
      return <Camera {...props} />;
    case "gameconsole":
    case "game console":
    case "game_console":
      return <Gamepad2 {...props} />;
    case "server":
      return <Server {...props} />;
    case "iot":
    case "iot device":
      return <Cpu {...props} />;
    case "wearable":
      return <Watch {...props} />;
    case "speaker":
      return <Speaker {...props} />;
    case "nas":
      return <HardDrive {...props} />;
    default:
      return <HelpCircle {...props} />;
  }
}

/* ───────────────────────── Vendor Logo ───────────────────────── */

interface VendorLogoProps {
  vendor: string;
  size?: number;
  className?: string;
}

function normalizeVendor(vendor: string): string {
  const v = vendor.toLowerCase();
  if (v.includes("apple")) return "apple";
  if (v.includes("samsung")) return "samsung";
  if (v.includes("xiaomi") || v.includes("redmi") || v.includes("poco")) return "xiaomi";
  if (v.includes("huawei")) return "huawei";
  if (v.includes("vivo")) return "vivo";
  if (v.includes("google")) return "google";
  if (v.includes("microsoft")) return "microsoft";
  if (v.includes("sony")) return "sony";
  if (v === "lg" || v.startsWith("lg ") || v.includes("lg electronics")) return "lg";
  if (v.includes("tp-link") || v.includes("tplink")) return "tplink";
  if (v.includes("zte")) return "zte";
  if (v.includes("d-link") || v.includes("dlink")) return "dlink";
  if (v.includes("cisco")) return "cisco";
  if (v.includes("netgear")) return "netgear";
  if (v.includes("ubiquiti")) return "ubiquiti";
  if (v.includes("asus")) return "asus";
  if (v.includes("lenovo")) return "lenovo";
  if (v.includes("dell")) return "dell";
  if (v === "hp" || v.startsWith("hp ") || v.includes("hewlett")) return "hp";
  if (v.includes("intel")) return "intel";
  if (v.includes("oneplus")) return "oneplus";
  if (v.includes("oppo")) return "oppo";
  if (v.includes("realme")) return "realme";
  if (v.includes("nothing")) return "nothing";
  if (v.includes("honor")) return "honor";
  if (v.includes("motorola")) return "motorola";
  if (v.includes("nokia")) return "nokia";
  if (v.includes("raspberry")) return "raspberry";
  if (v.includes("mikrotik")) return "mikrotik";
  if (v.includes("synology")) return "synology";
  if (v.includes("qnap")) return "qnap";
  if (v.includes("espressif")) return "espressif";
  if (v.includes("arduino")) return "arduino";
  if (v.includes("sonos")) return "sonos";
  if (v.includes("roku")) return "roku";
  if (v.includes("epson")) return "epson";
  if (v.includes("dahua")) return "dahua";
  if (v.includes("hikvision")) return "hikvision";
  if (v.includes("reolink")) return "reolink";
  if (v.includes("tenda")) return "tenda";
  if (v.includes("ugreen")) return "ugreen";
  if (v.includes("imilab") || v.includes("chuangmi") || v.includes("创米")) return "imilab";
  if (v.includes("foxconn") || v.includes("cloud network technology")) return "foxconn";
  if (v.includes("imou")) return "imou";
  if (v.includes("ezviz")) return "ezviz";
  if (v.includes("china dragon")) return "chinadragon";
  if (v.includes("panasonic")) return "panasonic";
  if (v.includes("meizu")) return "meizu";
  if (v.includes("shelly")) return "shelly";
  if (v.includes("philips") || v.includes("hue bridge")) return "philips";
  if (v.includes("playstation")) return "playstation";
  if (v.includes("broadcom")) return "broadcom";
  if (v.includes("qualcomm")) return "qualcomm";
  if (v.includes("mediatek") || v.includes("media tek")) return "mediatek";
  if (v.includes("nvidia")) return "nvidia";
  if (/amd/.test(v) || v.includes("advanced micro devices")) return "amd";
  if (v.includes("acer")) return "acer";
  if (v.includes("msi") || v.includes("micro-star")) return "msi";
  if (v.includes("razer")) return "razer";
  if (v.includes("valve")) return "valve";
  if (v.includes("steam")) return "steam";
  if (v.includes("tesla")) return "tesla";
  if (v.includes("bosch")) return "bosch";
  if (v.includes("siemens")) return "siemens";
  if (/ring/.test(v)) return "ring";
  if (v.includes("wyze")) return "wyze";
  if (v.includes("dji")) return "dji";
  if (v.includes("amazon")) return "amazon";
  if (v.includes("nintendo")) return "nintendo";
  return "";
}

/** Official brand marks from Simple Icons (https://simpleicons.org) */
const SIMPLE_VENDOR_ICONS: Record<string, SimpleIcon> = {
  apple: siApple,
  samsung: siSamsung,
  xiaomi: siXiaomi,
  huawei: siHuawei,
  vivo: siVivo,
  google: siGoogle,
  sony: siSony,
  lg: siLg,
  tplink: siTplink,
  cisco: siCisco,
  netgear: siNetgear,
  ubiquiti: siUbiquiti,
  asus: siAsus,
  lenovo: siLenovo,
  dell: siDell,
  hp: siHp,
  intel: siIntel,
  oneplus: siOneplus,
  oppo: siOppo,
  honor: siHonor,
  motorola: siMotorola,
  nokia: siNokia,
  raspberry: siRaspberrypi,
  mikrotik: siMikrotik,
  synology: siSynology,
  qnap: siQnap,
  espressif: siEspressif,
  arduino: siArduino,
  sonos: siSonos,
  roku: siRoku,
  epson: siEpson,
  playstation: siPlaystation,
  broadcom: siBroadcom,
  qualcomm: siQualcomm,
  mediatek: siMediatek,
  nvidia: siNvidia,
  amd: siAmd,
  acer: siAcer,
  msi: siMsi,
  razer: siRazer,
  steam: siSteam,
  valve: siValve,
  tesla: siTesla,
  bosch: siBosch,
  siemens: siSiemens,
  ring: siRing,
  wyze: siWyze,
  dji: siDji,
  panasonic: siPanasonic,
  meizu: siMeizu,
  shelly: siShelly,
  philips: siPhilipshue,
  imou: siImou,
};

/** Simple monochrome SVG brand marks — 20×20, currentColor */
const VENDOR_SVGS: Record<string, React.FC<{ size: number }>> = {
  apple: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M15.5 17.2c-.7 1-1.5 2-2.6 2s-1.6-.6-2.9-.6c-1.4 0-1.8.6-2.9.6s-1.7-.9-2.5-1.9C3 15.2 2.5 12.6 3.5 10.6c.7-1.4 2-2.3 3.4-2.3 1.3 0 2.1.7 3.1.7.9 0 1.5-.7 3-.7 1.2 0 2.4.7 3.1 1.9-2.7 1.5-2.3 5.2.4 6.8zM12 3.5c.6-.7 1-1.7.9-2.7-.9 0-2 .6-2.6 1.3-.5.6-1 1.6-.8 2.6 1 .1 2-.5 2.5-1.2z"/>
    </svg>
  ),
  samsung: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <ellipse cx="10" cy="10" rx="9" ry="6" fill="none" stroke="currentColor" strokeWidth="1.5"/>
      <text x="10" y="12.5" textAnchor="middle" fontSize="7" fontWeight="bold" fill="currentColor">S</text>
    </svg>
  ),
  xiaomi: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <rect x="2" y="2" width="16" height="16" rx="3" fill="none" stroke="currentColor" strokeWidth="1.4"/>
      <text x="10" y="13.5" textAnchor="middle" fontSize="9" fontWeight="bold" fill="currentColor">MI</text>
    </svg>
  ),
  huawei: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M10 3c-2 0-3.5 1.2-4 3-.3 1.2.2 2.5 1 3.3L10 12l3-2.7c.8-.8 1.3-2.1 1-3.3-.5-1.8-2-3-4-3z"/>
      <circle cx="10" cy="10" r="1.5"/>
      <path d="M5.5 12c-1.5.8-2 2.5-1.5 4 .5 1.5 2 2.5 3.5 2.3L10 17l2.5 1.3c1.5.2 3-.8 3.5-2.3.5-1.5 0-3.2-1.5-4L10 15.5l-4.5-3.5z"/>
    </svg>
  ),
  google: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M10 4c2.2 0 3.8.9 4.7 1.7l-1.9 1.9C12.2 7.1 11.2 6.7 10 6.7c-2.4 0-4.4 2-4.4 4.4s2 4.4 4.4 4.4c2.8 0 3.8-2 3.9-3H10v-2.5h6.5c.1.7.2 1.4.2 2.1 0 4.5-3 7.2-6.7 7.2C6 19.3 3 16.3 3 11.1S6 3 10 3z"/>
    </svg>
  ),
  microsoft: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <rect x="2" y="2" width="7.5" height="7.5" rx="1"/>
      <rect x="10.5" y="2" width="7.5" height="7.5" rx="1"/>
      <rect x="2" y="10.5" width="7.5" height="7.5" rx="1"/>
      <rect x="10.5" y="10.5" width="7.5" height="7.5" rx="1"/>
    </svg>
  ),
  sony: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="14" textAnchor="middle" fontSize="11" fontWeight="bold" fontStyle="italic" fill="currentColor">S</text>
    </svg>
  ),
  lg: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.4"/>
      <text x="10" y="13" textAnchor="middle" fontSize="8" fontWeight="bold" fill="currentColor">LG</text>
    </svg>
  ),
  tplink: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M3 10h4l1-4h4l1 4h4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"/>
      <circle cx="10" cy="10" r="2"/>
    </svg>
  ),
  dlink: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="13.5" textAnchor="middle" fontSize="10" fontWeight="bold" fill="currentColor">D</text>
      <path d="M14 5.5a4 4 0 010 9" fill="none" stroke="currentColor" strokeWidth="1.2"/>
    </svg>
  ),
  cisco: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <rect x="3" y="6" width="3" height="10" rx="0.5"/>
      <rect x="8.5" y="4" width="3" height="12" rx="0.5"/>
      <rect x="14" y="7" width="3" height="9" rx="0.5"/>
    </svg>
  ),
  netgear: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="13.5" textAnchor="middle" fontSize="9" fontWeight="bold" fill="currentColor">N</text>
      <path d="M4 16h12" stroke="currentColor" strokeWidth="1.5"/>
    </svg>
  ),
  ubiquiti: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.4"/>
      <text x="10" y="13.5" textAnchor="middle" fontSize="10" fontWeight="bold" fill="currentColor">U</text>
    </svg>
  ),
  asus: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="13" textAnchor="middle" fontSize="8" fontWeight="bold" fill="currentColor">ASUS</text>
    </svg>
  ),
  lenovo: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <rect x="2" y="7" width="16" height="6" rx="1" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <text x="10" y="12" textAnchor="middle" fontSize="5.5" fontWeight="bold" fill="currentColor">LENOVO</text>
    </svg>
  ),
  dell: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <text x="10" y="13" textAnchor="middle" fontSize="9" fontWeight="bold" fill="currentColor">E</text>
      <line x1="15" y1="5" x2="18" y2="5" stroke="currentColor" strokeWidth="1.3"/>
    </svg>
  ),
  hp: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <text x="10" y="13" textAnchor="middle" fontSize="8" fontWeight="bold" fill="currentColor">hp</text>
    </svg>
  ),
  intel: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="9" textAnchor="middle" fontSize="5" fontWeight="bold" fill="currentColor">intel</text>
      <line x1="3" y1="11.5" x2="17" y2="11.5" stroke="currentColor" strokeWidth="0.8"/>
      <text x="10" y="16" textAnchor="middle" fontSize="4" fill="currentColor">CORE</text>
    </svg>
  ),
  oneplus: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <text x="8" y="14" textAnchor="middle" fontSize="11" fontWeight="bold" fill="currentColor">1</text>
      <text x="14" y="12" textAnchor="middle" fontSize="8" fontWeight="bold" fill="currentColor">+</text>
    </svg>
  ),
  oppo: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="13.5" textAnchor="middle" fontSize="10" fontWeight="bold" fill="currentColor">O</text>
    </svg>
  ),
  vivo: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="14" textAnchor="middle" fontSize="11" fontWeight="bold" fill="currentColor">V</text>
    </svg>
  ),
  realme: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <text x="10" y="13.5" textAnchor="middle" fontSize="9" fontWeight="bold" fill="currentColor">R</text>
    </svg>
  ),
  nothing: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <circle cx="10" cy="6" r="2"/>
      <rect x="8.5" y="10" width="3" height="6" rx="1.5"/>
    </svg>
  ),
  honor: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="14" textAnchor="middle" fontSize="11" fontWeight="bold" fill="currentColor">H</text>
    </svg>
  ),
  motorola: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M4 15L10 4l6 11" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"/>
      <line x1="7" y1="10" x2="13" y2="10" stroke="currentColor" strokeWidth="1.5"/>
    </svg>
  ),
  nokia: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <text x="10" y="14" textAnchor="middle" fontSize="8" fontWeight="bold" fill="currentColor">NOKIA</text>
    </svg>
  ),
  raspberry: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M10 3c-1.5 0-3 1-3.5 2.5C6 6.5 5.5 8 6 9.5c.5 1.5 1.5 2.5 2.5 3.3-.5.5-.8 1.2-.8 2 0 1.5 1 2.7 2.3 2.7s2.3-1.2 2.3-2.7c0-.8-.3-1.5-.8-2 1-.8 2-1.8 2.5-3.3.5-1.5 0-3-.5-4C13 4 11.5 3 10 3z"/>
      <circle cx="8" cy="7" r="0.8"/>
      <circle cx="12" cy="7" r="0.8"/>
    </svg>
  ),
  amazon: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M4 11c3 2 6 3 9 3 1.5 0 2.5-.3 3-.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"/>
      <path d="M14 13.5l2 2-2 2" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"/>
      <text x="10" y="8" textAnchor="middle" fontSize="5.5" fill="currentColor">amazon</text>
    </svg>
  ),
  nintendo: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <rect x="2" y="5" width="6.5" height="10" rx="2" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <rect x="11.5" y="5" width="6.5" height="10" rx="2" fill="none" stroke="currentColor" strokeWidth="1.3"/>
      <circle cx="5.25" cy="9" r="1"/>
      <circle cx="14.75" cy="11" r="1"/>
    </svg>
  ),
  ugreen: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
      <rect width="100" height="100" rx="24" fill="#007934" />
      <path
        transform="translate(12.98 12.35) scale(0.4937)"
        fill="#FFFFFF"
        d="M36.21,56.43c8.12,16.43,15.61,13.88,24.28,29.62V39.6c0-15.55-12.96-28.15-28.95-28.15v26.39c.26,5.25,.53,10.23,4.67,18.6Zm24.28,78.24v-24.2c.16-12.01-7.13-26.61-16.7-33.75-3.94-3.35-8-6.82-12.25-14.49v37.98c0,19.49,13.67,36.08,32.41,40.86-2.09-1.4-3.45-3.74-3.45-6.39ZM118.46,37.83V11.44c-15.99,0-28.95,12.6-28.95,28.15v46.45c4.25-7.68,8.31-11.15,12.26-14.5,9.57-7.12,16.86-21.77,16.7-33.72Zm-32.41,103.22c18.74-4.77,32.41-21.37,32.41-40.86,0,0,0-37.98,0-37.98-4.25,7.67-8.31,11.14-12.25,14.49-9.61,7.16-16.85,21.76-16.7,33.75v24.2c0,2.65-1.37,4.99-3.45,6.39Z"
      />
    </svg>
  ),
  ezviz: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" aria-hidden="true">
      <text x="10" y="12.7" textAnchor="middle" fontSize="5.4" fontWeight="800" letterSpacing="0.1" fill="#12A6E8" fontFamily="sans-serif">EZVIZ</text>
    </svg>
  ),
  chinadragon: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" aria-hidden="true">
      <rect x="1" y="1" width="18" height="18" rx="4.5" fill="#B4232A"/>
      <text x="10" y="12.9" textAnchor="middle" fontSize="5.7" fontWeight="800" letterSpacing="0.15" fill="#fff" fontFamily="sans-serif">CDT</text>
    </svg>
  ),
};

function brandColor(icon: SimpleIcon): { color?: string; mono: boolean } {
  const hex = icon.hex.replace("#", "");
  if (hex.length !== 6) return { mono: true };
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  const luminance = 0.299 * r + 0.587 * g + 0.114 * b;
  // Near-black / near-white brand colors are rendered with the theme text
  // color so they stay readable in both light and dark themes.
  if (!Number.isFinite(luminance) || luminance < 45 || luminance > 232) {
    return { mono: true };
  }
  return { color: `#${hex}`, mono: false };
}

export function hasVendorLogo(vendor?: string | null): boolean {
  if (!vendor) return false;
  const key = normalizeVendor(vendor);
  if (!key) return false;
  return Boolean(
    IMAGE_VENDOR_LOGOS[key] || COLOR_VENDOR_LOGOS[key] || SIMPLE_VENDOR_ICONS[key] || VENDOR_SVGS[key]
  );
}

export function VendorLogo({ vendor, size = 18, className }: VendorLogoProps) {
  if (!vendor) return null;
  const key = normalizeVendor(vendor);
  const imageLogo = key ? IMAGE_VENDOR_LOGOS[key] : undefined;
  if (imageLogo) {
    return (
      <span
        className={`vendor-logo vendor-logo-image ${className || ""}`}
        title={vendor}
        style={{ width: size, height: size }}
      >
        <img src={imageLogo.light} alt="" className={imageLogo.dark ? "vendor-logo-img-light" : undefined} />
        {imageLogo.dark && <img src={imageLogo.dark} alt="" className="vendor-logo-img-dark" />}
      </span>
    );
  }
  const colorLogo = key ? COLOR_VENDOR_LOGOS[key] : undefined;
  if (colorLogo) {
    const style = {
      "--vendor-color": colorLogo.color,
      "--vendor-color-dark": colorLogo.darkColor ?? colorLogo.color,
    } as React.CSSProperties;
    return (
      <span
        className={`vendor-logo vendor-logo-color ${className || ""}`}
        title={vendor}
        style={style}
      >
        <svg
          width={size}
          height={size}
          viewBox={colorLogo.viewBox}
          preserveAspectRatio="xMidYMid meet"
          fill="currentColor"
          aria-hidden="true"
        >
          {colorLogo.paths.map((entry, i) => {
            if (typeof entry === "string") {
              return <path key={i} d={entry} />;
            }
            if (entry.darkFill) {
              const style = {
                "--brand-fill": entry.fill,
                "--brand-fill-dark": entry.darkFill,
              } as React.CSSProperties;
              return <path key={i} className="brand-path-dual" d={entry.d} style={style} />;
            }
            return <path key={i} d={entry.d} fill={entry.fill} />;
          })}
        </svg>
      </span>
    );
  }
  const brand = key ? SIMPLE_VENDOR_ICONS[key] : undefined;
  if (brand) {
    const { color, mono } = brandColor(brand);
    return (
      <span
        className={`vendor-logo ${mono ? "vendor-logo-mono" : ""} ${className || ""}`}
        title={vendor}
        style={color ? { color } : undefined}
      >
        <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d={brand.path} />
        </svg>
      </span>
    );
  }
  const Svg = key ? VENDOR_SVGS[key] : null;
  if (!Svg) return null;
  return (
    <span className={`vendor-logo ${className || ""}`} title={vendor}>
      <Svg size={size} />
    </span>
  );
}

/* ───────────────────────── OS Icon ───────────────────────── */

interface OsIconProps {
  os: string;
  size?: number;
  className?: string;
}

function normalizeOs(os: string): string {
  const o = os.toLowerCase();
  if (o.includes("windows") || o.includes("win")) return "windows";
  if (o.includes("mac") || o.includes("darwin") || o.includes("osx")) return "macos";
  if (o.includes("android")) return "android";
  if (o.includes("ios") || o.includes("iphone") || o.includes("ipad")) return "ios";
  if (o.includes("ubuntu")) return "ubuntu";
  if (o.includes("debian")) return "debian";
  if (o.includes("arch")) return "archlinux";
  if (o.includes("fedora")) return "fedora";
  if (o.includes("linux")) return "linux";
  return "";
}

const OS_SVGS: Record<string, React.FC<{ size: number }>> = {
  windows: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M2 4.5l7-1v7.5H2V4.5zm8-1.2l8-1.3v9H10V3.3zM18 11H10v7.5l8-1.1V11zM2 11h7v7.5l-7-1V11z"/>
    </svg>
  ),
  macos: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M15.5 17.2c-.7 1-1.5 2-2.6 2s-1.6-.6-2.9-.6c-1.4 0-1.8.6-2.9.6s-1.7-.9-2.5-1.9C3 15.2 2.5 12.6 3.5 10.6c.7-1.4 2-2.3 3.4-2.3 1.3 0 2.1.7 3.1.7.9 0 1.5-.7 3-.7 1.2 0 2.4.7 3.1 1.9-2.7 1.5-2.3 5.2.4 6.8zM12 3.5c.6-.7 1-1.7.9-2.7-.9 0-2 .6-2.6 1.3-.5.6-1 1.6-.8 2.6 1 .1 2-.5 2.5-1.2z"/>
    </svg>
  ),
  linux: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <ellipse cx="10" cy="12" rx="5.5" ry="6" fill="none" stroke="currentColor" strokeWidth="1.2"/>
      <circle cx="8.5" cy="9" r="1"/>
      <circle cx="11.5" cy="9" r="1"/>
      <ellipse cx="10" cy="11.5" rx="2" ry="1.2" fill="none" stroke="currentColor" strokeWidth="0.8"/>
      <path d="M10 2c-1 0-2 1-2 2.5S9 7 10 8c1-1 2-2 2-3.5S11 2 10 2z"/>
    </svg>
  ),
  android: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <rect x="5" y="9" width="10" height="8" rx="2"/>
      <rect x="6" y="5" width="8" height="5" rx="1.5"/>
      <circle cx="8" cy="7" r="0.8"/>
      <circle cx="12" cy="7" r="0.8"/>
      <path d="M4 9l-1.5-3M16 9l1.5-3"/>
      <rect x="7" y="2" width="1.5" height="3" rx="0.75"/>
      <rect x="11.5" y="2" width="1.5" height="3" rx="0.75"/>
    </svg>
  ),
  ios: ({ size }) => (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="currentColor">
      <path d="M15.5 17.2c-.7 1-1.5 2-2.6 2s-1.6-.6-2.9-.6c-1.4 0-1.8.6-2.9.6s-1.7-.9-2.5-1.9C3 15.2 2.5 12.6 3.5 10.6c.7-1.4 2-2.3 3.4-2.3 1.3 0 2.1.7 3.1.7.9 0 1.5-.7 3-.7 1.2 0 2.4.7 3.1 1.9-2.7 1.5-2.3 5.2.4 6.8zM12 3.5c.6-.7 1-1.7.9-2.7-.9 0-2 .6-2.6 1.3-.5.6-1 1.6-.8 2.6 1 .1 2-.5 2.5-1.2z"/>
    </svg>
  ),
};

/** Official monochrome OS marks from Simple Icons. */
const OS_SIMPLE_ICONS: Record<string, SimpleIcon> = {
  linux: siLinux,
  ubuntu: siUbuntu,
  debian: siDebian,
  archlinux: siArchlinux,
  fedora: siFedora,
  macos: siApple,
  android: siAndroid,
  ios: siIos,
};

export function OsIcon({ os, size = 16, className }: OsIconProps) {
  if (!os) return null;
  const key = normalizeOs(os);
  const brand = key ? OS_SIMPLE_ICONS[key] : undefined;
  if (brand) {
    return (
      <span
        className={`os-icon ${className || ""}`}
        title={brand.title}
        style={{ display: "inline-flex", alignItems: "center" }}
      >
        <svg
          width={size}
          height={size}
          viewBox="0 0 24 24"
          fill="currentColor"
          aria-hidden="true"
        >
          <path d={brand.path} />
        </svg>
      </span>
    );
  }
  // Windows has no Simple Icons mark; use the local fallback below.
  const Svg = key ? OS_SVGS[key] : null;
  if (!Svg) return null;
  return (
    <span className={`os-icon ${className || ""}`} title={os} style={{ display: "inline-flex", alignItems: "center" }}>
      <Svg size={size} />
    </span>
  );
}

/* ───────────────────── Interface Type Icon ───────────────────── */


const IFACE_TYPE_CONFIG: Record<InterfaceType, { icon: React.ElementType; color: string; label: string }> = {
  wifi:        { icon: Wifi,              color: "#22c55e", label: "Wi-Fi" },
  ethernet:    { icon: Cable,             color: "#3b82f6", label: "Ethernet" },
  loopback:    { icon: MonitorSmartphone, color: "#6b7280", label: "Loopback" },
  vmware:      { icon: Globe,             color: "#f97316", label: "VMware" },
  virtual_box: { icon: Globe,             color: "#8b5cf6", label: "VirtualBox" },
  bridge:      { icon: Network,           color: "#06b6d4", label: "Bridge" },
  tunnel:      { icon: Radio,             color: "#a855f7", label: "Tunnel" },
  cellular:    { icon: Smartphone,        color: "#ec4899", label: "Cellular" },
  docker:      { icon: Network,           color: "#0ea5e9", label: "Docker" },
  wireguard:   { icon: Radio,             color: "#8b5cf6", label: "WireGuard" },
  unknown:     { icon: HelpCircle,        color: "#6b7280", label: "Unknown" },
};

export function InterfaceTypeIcon({ ifaceType, size = 16, className }: { ifaceType: InterfaceType; size?: number; className?: string }) {
  const config = IFACE_TYPE_CONFIG[ifaceType] || IFACE_TYPE_CONFIG.unknown;
  const IconComp = config.icon;
  return (
    <span
      className={`iface-type-icon ${className || ""}`}
      title={config.label}
      style={{ display: "inline-flex", alignItems: "center", color: config.color }}
    >
      <IconComp size={size} />
    </span>
  );
}
