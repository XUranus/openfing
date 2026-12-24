import { ShieldAlert } from "lucide-react";
import { useScan } from "../context/ScanContext";
import { useTranslation } from "../i18n";

/** Shared banner shown on pages with scan entry points when elevation is needed. */
export default function ElevationBanner() {
  const { needsElevation, requestElevation, dismissElevation } = useScan();
  const { t } = useTranslation();

  if (!needsElevation) return null;

  return (
    <div className="permission-banner">
      <ShieldAlert size={18} />
      <div className="permission-info">
        <strong>{t("dashboard.elevationRequired")}</strong>
        <p>{t("dashboard.elevationHint")}</p>
      </div>
      <button className="permission-btn" onClick={requestElevation}>
        {t("dashboard.grantPermission")}
      </button>
      <button className="error-dismiss" onClick={dismissElevation}>×</button>
    </div>
  );
}
