// The web app manifest for one Mac's page, so a phone that adds it to its home screen opens that Mac's Harness.

export function manifest(room: string) {
  const start = `/m/${room}/`;
  return {
    name: "Harness",
    short_name: "Harness",
    id: start,
    start_url: start,
    scope: start,
    display: "standalone",
    background_color: "#1c1c1e",
    theme_color: "#1c1c1e",
    icons: [
      { src: "/icon-192.png", sizes: "192x192", type: "image/png" },
      { src: "/icon-512.png", sizes: "512x512", type: "image/png" },
      { src: "/icon-maskable.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
    ],
  };
}
