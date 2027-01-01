import { useMemo } from "react";
import qrcode from "qrcode-generator";

// The code that links a phone, as a QR code, with the `steps` to scan it. Drawn here, so it goes nowhere else: whoever scans it could take over
// the link.
export function LinkingCode({ code, label, steps }: { code: string; label: string; steps: string[] }) {
  const { size, path } = useMemo(() => {
    const qr = qrcode(0, "L");
    qr.addData(code);
    qr.make();
    const n = qr.getModuleCount();
    let path = "";
    for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) if (qr.isDark(r, c)) path += `M${c + 4} ${r + 4}h1v1h-1z`;
    return { size: n + 8, path };
  }, [code]);
  return (
    <div className="inbox-link">
      <svg role="img" aria-label={label} width={size * 4} height={size * 4} viewBox={`0 0 ${size} ${size}`} shapeRendering="crispEdges">
        <rect width={size} height={size} fill="#fff" />
        <path d={path} fill="#000" />
      </svg>
      <ol>
        {steps.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ol>
    </div>
  );
}
