import { useMemo } from "react";
import qrcode from "qrcode-generator";

// The pairing link as a QR code. The code and the Mac's key ride in the fragment (after #), which the browser never
// sends to the relay; the loader reads them from there (relay/loader/address.js). Encoded here, so the link goes
// nowhere else.
export function PairingCode({ link }: { link: string }) {
  const { size, path } = useMemo(() => {
    const qr = qrcode(0, "M");
    qr.addData(link);
    qr.make();
    const n = qr.getModuleCount();
    let path = "";
    for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) if (qr.isDark(r, c)) path += `M${c + 4} ${r + 4}h1v1h-1z`;
    return { size: n + 8, path }; // 4 modules of quiet zone on each side
  }, [link]);
  // A whole number of CSS pixels per module keeps the edges sharp: about 160 to 200 px for this link's length.
  const px = size * Math.max(3, Math.round(170 / size));
  return (
    <svg className="pairing-code" role="img" aria-label="QR code for pairing your phone" width={px} height={px} viewBox={`0 0 ${size} ${size}`} shapeRendering="crispEdges">
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  );
}
