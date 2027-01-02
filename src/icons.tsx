import { type ReactNode } from "react";
import { SERVICE_SHAPES } from "./settings/window/serviceShapes";

// 12px line icons drawn in the icon colour (--icon): a panel group's type on its heading, or, with a `label`
// (read out and shown on hover), what a pull request row says about you. `className` adds to "icon", for an icon that
// keeps its own colour wherever it appears.
function Icon({ children, label, className }: { children: ReactNode; label?: string; className?: string }) {
  return (
    <svg
      className={className ? `icon ${className}` : "icon"}
      viewBox="0 0 12 12"
      width="12"
      height="12"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : "true"}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {label && <title>{label}</title>}
      {children}
    </svg>
  );
}

const MenuIcon = () => (
  <Icon>
    <path d="M2 3.5h8M2 6h8M2 8.5h8" />
  </Icon>
);

// With a `label`, it stands for a paused queue, as before a paused project's name.
const PauseIcon = ({ label, className }: { label?: string; className?: string }) => (
  <Icon label={label} className={className}>
    <path d="M4 2.5v7M8 2.5v7" />
  </Icon>
);

const PlayIcon = () => (
  <Icon>
    <path d="M3.5 2.2v7.6L9.5 6z" />
  </Icon>
);

// Always green (styles.css .agent-icon): a robot, or GitHub's mark for an agent `onGitHub`. With a running agent's `number`, the digit sits to the left of the head, and the
// label is "Agent N", followed by the agent's `name` when it has one.
function AgentIcon({ label, number, name: agent, onGitHub }: { label?: string; number?: number; name?: string | null; onGitHub?: boolean }) {
  const place = onGitHub ? " on GitHub" : "";
  if (number === undefined) {
    return (
      <Icon label={label && `${label}${place}`} className="agent-icon">
        <AgentShapes onGitHub={onGitHub} />
      </Icon>
    );
  }
  const name = `${agent ? `Agent ${number}, ${agent}` : `Agent ${number}`}${place}`;
  return (
    <span className="icon agent-icon-numbered" role="img" aria-label={name} title={name}>
      <span className="agent-number" aria-hidden="true">
        {number}
      </span>
      <svg
        className="icon agent-icon"
        viewBox="0 0 12 12"
        width="12"
        height="12"
        aria-hidden="true"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <AgentShapes onGitHub={onGitHub} />
      </svg>
    </span>
  );
}

function AgentShapes({ onGitHub }: { onGitHub?: boolean }) {
  return onGitHub ? <GitHubShapes /> : <AgentHeadShapes />;
}

function AgentHeadShapes() {
  return (
    <>
      <rect x="2" y="4" width="8" height="6" rx="1.5" />
      <path d="M6 4V2" />
      <circle cx="4.5" cy="7" r="0.5" />
      <circle cx="7.5" cy="7" r="0.5" />
    </>
  );
}

function BubbleShape() {
  return <path d="M1.5 2.5h9v5.5H6l-2.5 2v-2h-2z" />;
}

// One green robot head per running worker (GitHub's mark for each of the `githubWorkers` among them), then one amber speech bubble per conversation, in a row, under one label
// (`summary`) that says how many there are.
function AgentBubbles({ workers, githubWorkers = 0, conversations, summary }: { workers: number; githubWorkers?: number; conversations: number; summary: string }) {
  const svg = {
    viewBox: "0 0 12 12",
    width: "12",
    height: "12",
    "aria-hidden": true,
    fill: "none",
    stroke: "currentColor",
    strokeWidth: "1.2",
    strokeLinecap: "round",
    strokeLinejoin: "round",
  } as const;
  return (
    <span className="icon agent-bubbles" role="img" aria-label={summary} title={summary}>
      {Array.from({ length: workers }, (_, i) => (
        <svg key={`w${i}`} className="icon agent-icon" {...svg}>
          <AgentShapes onGitHub={i < githubWorkers} />
        </svg>
      ))}
      {Array.from({ length: conversations }, (_, i) => (
        <svg key={`c${i}`} className="icon chat-icon" {...svg}>
          <BubbleShape />
        </svg>
      ))}
    </span>
  );
}

// Always orange (styles.css .chat-icon). `name`: the conversation's agent, named as a queue worker's is (db.rs
// `name_agent`); its hover text then reads "Chat, <name>".
const ConversationIcon = ({ name }: { name?: string | null }) => (
  <Icon label={name ? `Chat, ${name}` : "Chat"} className="chat-icon">
    <BubbleShape />
  </Icon>
);

const QrIcon = () => (
  <Icon>
    <path d="M1.5 1.5h3v3h-3zM7.5 1.5h3v3h-3zM1.5 7.5h3v3h-3zM7.5 7.5h1M10 7.5v1M7.5 10h3" />
  </Icon>
);

const TreeIcon = () => (
  <Icon>
    <path d="M1.5 3h3l1 1.2h5v5.3h-9z" />
  </Icon>
);

// A book: a context is reference material, not a working folder.
const ContextIcon = () => (
  <Icon>
    <path d="M2.5 10V2.5a1 1 0 0 1 1-1h6v8h-6a1 1 0 0 0 0 2h6" />
  </Icon>
);

const TrashIcon = () => (
  <Icon>
    <path d="M2 3h8M5 3V2h2v1M3 3l.5 7h5L9 3M5 5v3M7 5v3" />
  </Icon>
);

const PencilIcon = () => (
  <Icon>
    <path d="M8 2l2 2-6 6H2V8zM7 3l2 2" />
  </Icon>
);

const PullIcon = () => (
  <Icon>
    <circle cx="3" cy="2.5" r="1.2" />
    <circle cx="3" cy="9.5" r="1.2" />
    <circle cx="9" cy="9.5" r="1.2" />
    <path d="M3 3.7v4.6M9 8.3V5a1.5 1.5 0 0 0-1.5-1.5H5.5M7 2 5.5 3.5 7 5" />
  </Icon>
);

const FileIcon = () => (
  <Icon>
    <path d="M3 1.5h4l2.5 2.5v6.5h-6.5zM7 1.5V4h2.5" />
  </Icon>
);

// Code and a page of text: the two sides of the diff's view switch for a Markdown file.
const CodeIcon = () => (
  <Icon>
    <path d="M4 3 1.5 6 4 9M8 3l2.5 3L8 9" />
  </Icon>
);

const DocumentIcon = () => (
  <Icon>
    <path d="M3 1.5h4l2.5 2.5v6.5h-6.5zM7 1.5V4h2.5M4.5 6.2h3M4.5 8.2h3" />
  </Icon>
);

const ArtifactIcon = () => (
  <Icon>
    <rect x="1.5" y="2" width="9" height="8" rx="1" />
    <path d="M1.5 4.5h9M6 6v2.6M4.7 7.3h2.6" />
  </Icon>
);

// Jira's mark as a diamond with a smaller one inside.
const JiraIcon = () => (
  <Icon>
    <path d="M6 1 11 6 6 11 1 6ZM6 4 8 6 6 8 4 6Z" />
  </Icon>
);

// GitHub's mark on a 16px grid.
export const GITHUB_MARK =
  "M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z";

// The GitHub mark is a filled shape drawn on a 16px grid, so it overrides the line style and scales down.
function GitHubShapes() {
  return <path transform="scale(.75)" fill="currentColor" stroke="none" d={GITHUB_MARK} />;
}

const GitHubIcon = () => (
  <Icon>
    <GitHubShapes />
  </Icon>
);

const ExternalIcon = () => (
  <Icon>
    <path d="M5 2H2v8h8V7M7 2h3v3M10 2 5.5 6.5" />
  </Icon>
);

// Two stacked server units, each with its light: the servers agents left running for the user to look at.
const ServerIcon = () => (
  <Icon>
    <rect x="1.5" y="1.5" width="9" height="4" rx="1" />
    <rect x="1.5" y="6.5" width="9" height="4" rx="1" />
    <path d="M3.5 3.5h.01M3.5 8.5h.01" />
  </Icon>
);

// A stopwatch: a project's timers, which start a conversation on a cron schedule.
const TimerIcon = () => (
  <Icon>
    <circle cx="6" cy="6.75" r="4.25" />
    <path d="M6 6.75V4.5M5 1h2" />
  </Icon>
);

const MicIcon = () => (
  <Icon>
    <rect x="4.25" y="1" width="3.5" height="6" rx="1.75" />
    <path d="M2.5 5.5a3.5 3.5 0 0 0 7 0M6 9v2M4.5 11h3" />
  </Icon>
);

const ImageIcon = () => (
  <Icon>
    <rect x="1.5" y="2" width="9" height="8" rx="1" />
    <circle cx="4.2" cy="4.7" r="0.9" />
    <path d="m1.5 9 3-3 2 2 1.5-1.5 2.5 2.5" />
  </Icon>
);

// A paperclip: attach a photo or file to a reply.
const PaperclipIcon = () => (
  <Icon>
    <path d="M10 5.6 6.1 9.5a2.3 2.3 0 0 1-3.3-3.3l4.2-4.2a1.55 1.55 0 0 1 2.2 2.2L5.1 8.3a.8.8 0 0 1-1.1-1.1l3.6-3.6" />
  </Icon>
);

const PlusIcon = () => (
  <Icon>
    <path d="M6 2v8M2 6h8" />
  </Icon>
);

// Slack's mark as four rounded bars crossing like a #.
const SlackIcon = ({ label }: { label?: string }) => (
  <Icon label={label}>
    <path d="M4.5 1.5v9M7.5 1.5v9M1.5 4.5h9M1.5 7.5h9" />
  </Icon>
);

// A phone in a speech bubble: a WhatsApp conversation.
const WhatsappIcon = () => (
  <Icon>
    <path d="M1.5 10.5l.7-2.3a4.7 4.7 0 1 1 1.7 1.6zM4.6 4.2c-.4 1.6 1.6 3.6 3.2 3.3l.2-.9-1-.5-.5.4a2 2 0 0 1-.9-.9l.4-.5-.5-1z" />
  </Icon>
);

// A paper plane: a Telegram chat.
const TelegramIcon = () => (
  <Icon>
    <path d="M10.5 2 1.5 5.5l3 1.2 1.3 3.8zM4.5 6.7 10.5 2" />
  </Icon>
);

// A game controller's face: a Discord chat.
const DiscordIcon = () => (
  <Icon>
    <path d="M3.5 3.5c1.5-.5 3.5-.5 5 0 1 1.5 1.5 3 1.5 5-1 .75-1.5 1-2 1l-.5-1M3.5 3.5c-1 1.5-1.5 3-1.5 5 1 .75 1.5 1 2 1l.5-1M4 8c1.25.5 2.75.5 4 0M4.75 6v.25M7.25 6v.25" />
  </Icon>
);

const EnvelopeIcon = () => (
  <Icon>
    <path d="M1.5 2.5h9v7h-9zM1.5 3L6 6.5 10.5 3" />
  </Icon>
);
// A T in a rounded square, as on the Connections page: a Microsoft Teams chat.
const TeamsIcon = () => (
  <Icon>
    <path d="M3.5 1.5h5a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-5a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2zM4 4.5h4M6 4.5v4" />
  </Icon>
);
const InstagramIcon = () => (
  <Icon>
    <path d="M4 1.5h4A2.5 2.5 0 0 1 10.5 4v4A2.5 2.5 0 0 1 8 10.5H4A2.5 2.5 0 0 1 1.5 8V4A2.5 2.5 0 0 1 4 1.5zM6 4.2a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6zM8.4 3.6h.01" />
  </Icon>
);
const MessengerIcon = () => (
  <Icon>
    <path d="M6 1.5c2.5 0 4.5 1.8 4.5 4.1S8.5 9.7 6 9.7c-.5 0-1-.1-1.4-.2l-2 1 .2-1.9C2 7.8 1.5 6.8 1.5 5.6 1.5 3.3 3.5 1.5 6 1.5zM3.7 6.8l1.6-1.7 1.3 1 1.7-1.8" />
  </Icon>
);

// LinkedIn's mark as the Connections page draws it, halved from its 24px grid, with the line kept as thick as the others.
const LinkedInIcon = () => (
  <Icon>
    <g transform="scale(0.5)" strokeWidth="2.4">
      {SERVICE_SHAPES.linkedin}
    </g>
  </Icon>
);

// The System project's helper agents, each with a `label` read out and shown on hover: the judge's gavel, the
// triager's question mark, the context mapper's folded map and the issue reporter's light bulb.
const GavelIcon = ({ label }: { label?: string }) => (
  <Icon label={label}>
    <path d="M5 1.8l3.2 3.2M3.4 3.4l3.2 3.2M4.2 2.6l3.2 3.2M5.8 5.8l4.4 4.4M1.5 10.5h4" />
  </Icon>
);

const QuestionIcon = ({ label }: { label?: string }) => (
  <Icon label={label}>
    <path d="M4 4.2a2 2 0 1 1 2.8 1.8c-.5.3-.8.7-.8 1.3v.6M6 9.8v.2" />
  </Icon>
);

const MapIcon = ({ label }: { label?: string }) => (
  <Icon label={label}>
    <path d="M1.5 2.8l3-1.3 3 1.3 3-1.3v7.7l-3 1.3-3-1.3-3 1.3zM4.5 1.5v7.7M7.5 2.8v7.7" />
  </Icon>
);

const LightbulbIcon = ({ label }: { label?: string }) => (
  <Icon label={label}>
    <path d="M4.5 8.5c0-1-1.8-2-1.8-3.8a3.3 3.3 0 0 1 6.6 0c0 1.8-1.8 2.8-1.8 3.8zM4.6 10.5h2.8" />
  </Icon>
);

const TalkIcon = ({ label }: { label?: string }) => (
  <Icon label={label}>
    <BubbleShape />
  </Icon>
);

// A head and shoulders: the people in a chat.
const PersonIcon = () => (
  <Icon>
    <circle cx="6" cy="4" r="2" />
    <path d="M2 10.5a4 4 0 0 1 8 0" />
  </Icon>
);

const VoteIcon = () => (
  <Icon>
    <rect x="1.5" y="5.5" width="9" height="5" rx="0.75" />
    <path d="M4.5 7.5h3" />
    <path d="M4.5 4.5V1.5h3v3" />
  </Icon>
);

const QueueIcon = () => (
  <Icon>
    <path d="M2 3h8M2 6h8M2 9h5" />
  </Icon>
);

const SidebarIcon = () => (
  <Icon>
    <rect x="1.5" y="2" width="9" height="8" rx="1" />
    <path d="M4.5 2v8" />
  </Icon>
);

const BranchIcon = () => (
  <Icon>
    <circle cx="3" cy="2.5" r="1.2" />
    <circle cx="3" cy="9.5" r="1.2" />
    <circle cx="9" cy="3.5" r="1.2" />
    <path d="M3 3.7v4.6M9 4.7c0 2.3-6 1.8-6 3.6" />
  </Icon>
);

export { AgentBubbles, AgentIcon, ArtifactIcon, BranchIcon, CodeIcon, ContextIcon, ConversationIcon, DiscordIcon, DocumentIcon, EnvelopeIcon, ExternalIcon, FileIcon, GavelIcon, GitHubIcon, Icon, ImageIcon, InstagramIcon, JiraIcon, LinkedInIcon, LightbulbIcon, MapIcon, MenuIcon, MessengerIcon, MicIcon, PaperclipIcon, PauseIcon, PencilIcon, PersonIcon, PlayIcon, PlusIcon, PullIcon, QrIcon, QuestionIcon, QueueIcon, ServerIcon, SidebarIcon, SlackIcon, TalkIcon, TeamsIcon, TelegramIcon, TimerIcon, TrashIcon, TreeIcon, VoteIcon, WhatsappIcon };
