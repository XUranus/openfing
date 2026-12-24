import type { ReactNode, KeyboardEvent } from "react";
import { useBreakpoint, filterByPriority } from "../hooks/useBreakpoint";

/** Column definition with responsive priority. */
export interface Column<T> {
  /** Unique key, also used as CSS class: `col-{key}` */
  key: string;
  /** Header label (string or JSX) */
  header: ReactNode;
  /** Column width hint (number=px, string e.g. "200px") */
  width?: number | string;
  /**
   * Responsive priority: lower = more important.
   *  1 = always visible (IP, name, status)
   *  2 = tablet + desktop (vendor, type)
   *  3 = desktop only (MAC, OS, ports)
   * Default: 1
   */
  priority?: number;
  /** Render the cell content for one row */
  render: (row: T, index: number) => ReactNode;
}

/* ─────────────────────────────────────────────────────────────── */
/* New API: column definitions                                      */
/* ─────────────────────────────────────────────────────────────── */

interface GlassTableDataProps<T> {
  columns: Column<T>[];
  data: T[];
  rowKey: (row: T, index: number) => string;
  className?: string;
  emptyText?: string;
  onRowClick?: (row: T, index: number) => void;
  /** Optional extra class name for each row (e.g. dimmed offline rows). */
  rowClassName?: (row: T, index: number) => string | undefined;
}

export default function GlassTable<T>(props: GlassTableDataProps<T>): JSX.Element;
export default function GlassTable(props: GlassTableLegacyProps): JSX.Element;
export default function GlassTable(props: any): JSX.Element {
  if ("columns" in props) {
    return <ResponsiveTable {...props} />;
  }
  return <LegacyTable {...props} />;
}

/* ─────────── Responsive (new) ─────────── */

function ResponsiveTable<T>({
  columns,
  data,
  rowKey,
  className = "",
  emptyText,
  onRowClick,
  rowClassName,
}: GlassTableDataProps<T>) {
  const bp = useBreakpoint();
  const visible = filterByPriority(columns, bp);

  return (
    <div className={`table-wrap ${className}`}>
      <table>
        <thead>
          <tr>
            {visible.map((col) => (
              <th
                key={col.key}
                className={`col-${col.key}`}
                style={col.width != null ? { width: col.width } : undefined}
              >
                {col.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {data.length === 0 && emptyText ? (
            <tr>
              <td colSpan={visible.length} style={{ textAlign: "center", opacity: 0.5, padding: 24 }}>
                {emptyText}
              </td>
            </tr>
          ) : (
            data.map((row, i) => (
              <tr
                key={rowKey(row, i)}
                className={rowClassName?.(row, i) || undefined}
                style={onRowClick ? { cursor: "pointer" } : undefined}
                onClick={onRowClick ? () => onRowClick(row, i) : undefined}
                {...(onRowClick
                  ? {
                      tabIndex: 0,
                      role: "button" as const,
                      "aria-label": `Row ${i + 1}: ${String(visible[0]?.render(row, i) ?? "")}`,
                      onKeyDown: (e: KeyboardEvent<HTMLTableRowElement>) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          onRowClick(row, i);
                        }
                      },
                    }
                  : {})}
              >
                {visible.map((col) => (
                  <td key={col.key} className={`col-${col.key}`}>
                    {col.render(row, i)}
                  </td>
                ))}
              </tr>
            ))
          )}
        </tbody>
      </table>
    </div>
  );
}

/* ─────────── Legacy (backward compat) ─────────── */

interface GlassTableLegacyProps {
  headers: string[];
  colWidths?: (number | string | null)[];
  children: ReactNode;
  className?: string;
}

function LegacyTable({ headers, colWidths, children, className = "" }: GlassTableLegacyProps) {
  return (
    <div className={`table-wrap ${className}`}>
      <table>
        <thead>
          <tr>
            {headers.map((h, i) => (
              <th key={h} style={colWidths?.[i] != null ? { width: colWidths[i] } : undefined}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}
