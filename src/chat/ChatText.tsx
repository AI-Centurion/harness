import { AttachmentImage, Markdown, splitImages } from "../markdown";
import { withQueueLinks } from "./format";

// A message's text, and the images sent with it (their paths, one per line after the text, as withImages joins them).
export function ChatText({ text }: { text: string }) {
  const { text: words, images } = splitImages(text);
  return (
    <div className="chat-text">
      {words && <Markdown text={withQueueLinks(words)} />}
      {images.length > 0 && (
        <div className="log-images">
          {images.map((i) => (
            <AttachmentImage key={i} source={i} />
          ))}
        </div>
      )}
    </div>
  );
}
