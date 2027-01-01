import { useMemo } from "react";
import qrcode from "qrcode-generator";
import type { WhatsappStatus } from "./types";

// Drawn here, so the code goes nowhere else: whoever scans it could take over the link.
function QrCode({ text }: { text: string }) {
  const { size, path } = useMemo(() => {
    const qr = qrcode(0, "L");
    qr.addData(text);
    qr.make();
    const n = qr.getModuleCount();
    let path = "";
    for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) if (qr.isDark(r, c)) path += `M${c + 4} ${r + 4}h1v1h-1z`;
    return { size: n + 8, path };
  }, [text]);
  return (
    <svg role="img" aria-label="QR code for linking WhatsApp" width={size * 4} height={size * 4} viewBox={`0 0 ${size} ${size}`} shapeRendering="crispEdges">
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  );
}

// The button that links a WhatsApp account, then the code to scan.
export function LinkWhatsapp({ status, onLink, onCancel }: { status: WhatsappStatus; onLink: () => void; onCancel: () => void }) {
  if (status.state === "linking" && status.code)
    return (
      <div className="inbox-link">
        <QrCode text={status.code} />
        <ol>
          <li>Open WhatsApp on the phone.</li>
          <li>Go to Settings, then Linked devices.</li>
          <li>Tap Link a device and scan this code.</li>
        </ol>
        <button onClick={onCancel}>Cancel</button>
      </div>
    );
  return (
    <div className="inbox-link">
      <h3>Link WhatsApp</h3>
      <p>Read and answer your WhatsApp messages here.</p>
      <p className="inbox-warning">This link is unofficial, so WhatsApp may ban the number. Use a spare one.</p>
      {status.error && <p className="error">{status.error}</p>}
      <button className="primary" disabled={status.state === "starting"} onClick={onLink}>
        {status.state === "starting" ? "Starting…" : "Show QR code"}
      </button>
    </div>
  );
}
