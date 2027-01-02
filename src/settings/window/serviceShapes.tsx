// The marks of the services on the Connections page, drawn as lines on SettingsIcon's 24px grid.
export const SERVICE_SHAPES = {
  whatsapp: <path d="M4 20l1.4-4A8 8 0 1 1 8.5 19zM9 9c0 3 3 6 6 6l.8-1.8-2-1-1 .8A4 4 0 0 1 11 11.2l.8-1-1-2z" />,
  speechBox: <path d="M4 5h16v11H10l-4 4v-4H4zM8 10.5h8" />,
  speechBubble: <path d="M12 4c5 0 9 3.2 9 7.2s-4 7.2-9 7.2c-1 0-2-.1-2.9-.4L5 20l.8-3.4C4 15.3 3 13.4 3 11.2 3 7.2 7 4 12 4z" />,
  instagram: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="5" />
      <circle cx="12" cy="12" r="3.5" />
      <path d="M16.5 7.5h.01" />
    </>
  ),
  messenger: <path d="M12 3.5c4.7 0 8.5 3.5 8.5 7.9s-3.8 7.9-8.5 7.9c-.9 0-1.8-.1-2.6-.4L5.5 20.5l.4-3.6C4.4 15.5 3.5 13.5 3.5 11.4c0-4.4 3.8-7.9 8.5-7.9zM7.5 13.5l3-3.2 2.5 2 3.5-3.6" />,
  envelope: (
    <>
      <rect x="3" y="5" width="18" height="14" rx="2" />
      <path d="m4 7 8 6 8-6" />
    </>
  ),
  drive: <path d="M9 4h6l6 11-3 5H6l-3-5zM9 4l6 11h6M15 4 6 20M3 15h12" />,
  teams: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="3" />
      <path d="M8 9h8M12 9v7" />
    </>
  ),
  paperPlane: <path d="M21 4 3 11l6 2.5L11.5 20zM9 13.5 21 4" />,
  discord: <path d="M7 7c3-1 7-1 10 0 2 3 3 6 3 10-2 1.5-3 2-4 2l-1-2M7 7c-2 3-3 6-3 10 2 1.5 3 2 4 2l1-2M8 16c2.5 1 5.5 1 8 0M9.5 12v.5M14.5 12v.5" />,
  linkedin: (
    <>
      <rect x="4" y="4" width="16" height="16" rx="3" />
      <path d="M8 11v5M8 8h.01M12 16v-5M12 13c0-3 4-3 4 0v3" />
    </>
  ),
};
