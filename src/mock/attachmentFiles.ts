// The made-up photos and files the mock attaches to a text chat's reply (attachmentStates.ts).

const METER_SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="220" viewBox="0 0 320 220">
<rect width="320" height="220" fill="#cfc7b8"/><rect y="170" width="320" height="50" fill="#8a8172"/>
<rect x="95" y="35" width="130" height="135" rx="10" fill="#f4f1ea" stroke="#6b665c" stroke-width="3"/>
<rect x="112" y="55" width="96" height="30" rx="3" fill="#1f2933"/>
<text x="160" y="77" font-family="Menlo,monospace" font-size="19" fill="#9ef0a8" text-anchor="middle">04817.3</text>
<circle cx="135" cy="122" r="17" fill="none" stroke="#6b665c" stroke-width="3"/><path d="M135 122l9-11" stroke="#c2410c" stroke-width="3"/>
<circle cx="185" cy="122" r="17" fill="none" stroke="#6b665c" stroke-width="3"/><path d="M185 122l-12-5" stroke="#c2410c" stroke-width="3"/>
<rect x="150" y="170" width="20" height="50" fill="#6b665c"/></svg>`;

// The photo of an electricity meter, as a sent photo's `data:` URL.
export const METER_READING = `data:image/svg+xml;base64,${btoa(METER_SVG)}`;

// A file of `size` bytes: `start`, then zeros. One MiB of zeros is reused, so a file over 100 MiB takes little memory.
function fileOf(name: string, type: string, start: string, size: number) {
  const mebibyte = new Blob([new Uint8Array(1024 * 1024)]);
  const parts: BlobPart[] = [start];
  for (let left = size - start.length; left > 0; left -= mebibyte.size) parts.push(left >= mebibyte.size ? mebibyte : mebibyte.slice(0, left));
  return new File(parts, name, { type });
}

// The photo is 1.8 MB: its drawing, then a comment that pads it.
export const meterReading = () => fileOf("Meter reading.jpg", "image/svg+xml", METER_SVG.replace("</svg>", `<!--${" ".repeat(1_800_000 - METER_SVG.length - 7)}--></svg>`), 1_800_000);
export const signedLease = () => fileOf("Signed lease.pdf", "application/pdf", "%PDF-1.7\n", 240_000);
// Over the client's 100 MiB.
export const siteWalkthrough = () => fileOf("Site walkthrough.mov", "video/quicktime", "", 101 * 1024 * 1024);
