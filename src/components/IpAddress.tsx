interface IpAddressProps {
  ip: string;
  /** Interface subnet mask (e.g. 255.255.255.0) used to find the host part. */
  netmask?: string | null;
  className?: string;
}

/**
 * Split an IPv4 address into network prefix and host/device portion based on
 * the netmask. Under /24 (255.255.255.0) only the last octet is the device
 * number; under /16 the last two octets form the host part.
 */
export function splitIpForMask(
  ip: string,
  netmask?: string | null,
): { prefix: string; host: string } {
  const octets = ip.split(".");
  if (octets.length !== 4) {
    return { prefix: ip, host: "" };
  }

  let hostOctets = 1; // default to /24 host numbering when no mask is known
  if (netmask) {
    const maskParts = netmask.split(".").map((part) => Number(part));
    if (
      maskParts.length === 4 &&
      maskParts.every((n) => Number.isInteger(n) && n >= 0 && n <= 255)
    ) {
      const nonFullOctets = maskParts.filter((n) => n !== 255).length;
      hostOctets = Math.min(3, nonFullOctets);
      // /32 has no host part — treat the whole address as network prefix.
      if (maskParts.every((n) => n === 255)) {
        return { prefix: ip, host: "" };
      }
    }
  }

  const cut = 4 - hostOctets;
  return {
    prefix: `${octets.slice(0, cut).join(".")}.`,
    host: octets.slice(cut).join("."),
  };
}

export default function IpAddress({ ip, netmask, className }: IpAddressProps) {
  const { prefix, host } = splitIpForMask(ip, netmask);
  return (
    <span className={`mono ip-address ${className || ""}`} title={ip}>
      {prefix}
      {host && <strong className="ip-host">{host}</strong>}
    </span>
  );
}
