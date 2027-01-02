import { useRef } from "react";
import { FileIcon, PaperclipIcon } from "../icons";
import { ZoomImage } from "../images";
import { fileSize } from "./EmailMessage";
import { type Attachments } from "./useAttachments";

// The photos and files attached to a text chat's reply, above its box: each a tile with a preview, or a document icon
// for a file or a photo that cannot be drawn, its name, its size, and Remove.
export function AttachmentTiles({ state, sending }: { state: Attachments; sending: boolean }) {
  if (!state.attachments.length) return null;
  return (
    <div className="images">
      {state.attachments.map((a) => (
        <div key={a.id} className="image attachment">
          {a.preview ? (
            <ZoomImage src={a.preview} alt={a.name} />
          ) : (
            <span className="attachment-file" role="img" aria-label="File">
              <FileIcon />
            </span>
          )}
          <span className="attachment-about">
            <span className="attachment-name" title={a.name}>
              {a.name}
            </span>
            {a.problem ? <span className="error">{a.problem}</span> : <span className="muted">{sending ? "Sending…" : fileSize(a.size)}</span>}
          </span>
          <button type="button" aria-label={`Remove ${a.name}`} disabled={sending} onClick={() => state.remove(a)}>
            Remove
          </button>
        </div>
      ))}
    </div>
  );
}

// The paperclip at the left of the Send row, which opens the file picker for several photos or files of any type.
export function AttachButton({ state, disabled }: { state: Attachments; disabled: boolean }) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <>
      <input
        ref={input}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          void state.add([...(e.target.files ?? [])]);
          e.target.value = "";
        }}
      />
      <button type="button" className="close add-image" aria-label="Attach a photo or file" title="Attach a photo or file" disabled={disabled} onClick={() => input.current?.click()}>
        <PaperclipIcon />
      </button>
    </>
  );
}
