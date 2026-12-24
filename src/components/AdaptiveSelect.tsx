import { useEffect, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";
import { isAndroid } from "../utils/platform";

export interface SelectOption {
  value: string;
  label: ReactNode;
}

interface AdaptiveSelectProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  className?: string;
  ariaLabel?: string;
  disabled?: boolean;
  placeholder?: string;
}

function NativeSelect({
  value,
  options,
  onChange,
  className,
  ariaLabel,
  disabled,
}: AdaptiveSelectProps) {
  return (
    <select
      className={className}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      aria-label={ariaLabel}
      disabled={disabled}
    >
      {options.map((opt) => (
        <option key={opt.value} value={opt.value}>{opt.label}</option>
      ))}
    </select>
  );
}

/**
 * Desktop keeps the native <select>; Android renders a custom bottom-sheet
 * picker so dropdowns match the app styling and are touch friendly.
 */
export default function AdaptiveSelect(props: AdaptiveSelectProps) {
  if (!isAndroid) return <NativeSelect {...props} />;
  return <AndroidSheetSelect {...props} />;
}

function AndroidSheetSelect({
  value,
  options,
  onChange,
  className,
  ariaLabel,
  disabled,
  placeholder,
}: AdaptiveSelectProps) {
  const [open, setOpen] = useState(false);
  const selected = options.find((opt) => opt.value === value);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  const sheet = open
    ? createPortal(
        <>
          <div className="app-select-backdrop" onClick={() => setOpen(false)} />
          <div
            className={`app-select-sheet ${className ? `from-${className}` : ""}`}
            role="listbox"
            aria-label={ariaLabel}
          >
            <div className="app-select-sheet-handle" />
            <div className="app-select-options">
              {options.map((opt) => {
                const isSelected = opt.value === value;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    className={`app-select-option ${isSelected ? "selected" : ""}`}
                    onClick={() => {
                      onChange(opt.value);
                      setOpen(false);
                    }}
                  >
                    <span className="app-select-option-label">{opt.label}</span>
                    {isSelected && <Check size={18} className="app-select-check" />}
                  </button>
                );
              })}
            </div>
          </div>
        </>,
        document.body,
      )
    : null;

  return (
    <div className={`app-select ${open ? "open" : ""} ${className || ""}`}>
      <button
        type="button"
        className="app-select-trigger"
        onClick={() => setOpen((v) => !v)}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={ariaLabel}
        disabled={disabled}
      >
        <span className="app-select-value">
          {selected ? selected.label : placeholder || "—"}
        </span>
        <ChevronDown size={16} className="app-select-chevron" />
      </button>
      {sheet}
    </div>
  );
}
