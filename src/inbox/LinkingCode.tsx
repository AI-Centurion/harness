import { useMemo } from "react";
import qrcode from "qrcode-generator";

// The code that links WhatsApp, as a QR code. Drawn here, so it goes nowhere else: whoever scans it could take over
// the link.
export function LinkingCode({ code }: { code: string }) {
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
      <svg role="img" aria-label="QR code for linking WhatsApp" width={size * 4} height={size * 4} viewBox={`0 0 ${size} ${size}`} shapeRendering="crispEdges">
        <rect width={size} height={size} fill="#fff" />
        <path d={path} fill="#000" />
      </svg>
      <ol>
        <li>Open WhatsApp on the phone.</li>
        <li>Go to Settings, then Linked devices.</li>
        <li>Tap Link a device and scan this code.</li>
      </ol>
    </div>
  );
}
