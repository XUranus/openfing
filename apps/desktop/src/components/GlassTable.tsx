import type { ReactNode } from "react";

interface GlassTableProps {
  headers: string[];
  children: ReactNode;
  className?: string;
}

export default function GlassTable({ headers, children, className = "" }: GlassTableProps) {
  return (
    <div className={`table-wrap ${className}`}>
      <table>
        <thead>
          <tr>
            {headers.map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}
