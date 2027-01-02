//! Harness's commands: send a text, mark messages read, download a message's file, and unlink.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use whatsapp_rust::download::{ClientDownloadError, DownloadLimits, Downloadable};
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::{Client, DeregistrationOutcome, Jid, Server};

use crate::content::ServiceData;
use crate::helper::Helper;
use crate::protocol::{Command, Event, Message};

/// Carries out `command` and answers it.
pub async fn answer(helper: &Helper, client: &Arc<Client>, command: Command) {
    let mut answer = Event { kind: "answer", request: command.request, ..Event::default() };
    let done = tokio::time::timeout(Duration::from_secs(90), async {
        match command.kind.as_str() {
            "send" => send(helper, client, &command).await,
            "read" => mark_read(client, &command).await,
            "download" => download(helper, client, &command).await.map(|file| answer.file = file.display().to_string()),
            "unlink" => unlink(client).await,
            other => Err(format!("unknown command \"{other}\"")),
        }
    });
    let result = done.await.unwrap_or_else(|_| Err("WhatsApp did not answer in time.".into()));
    answer.error = result.as_ref().err().cloned().unwrap_or_default();
    helper.output.emit(&answer);
    if command.kind == "unlink" && result.is_ok() {
        helper.stop("");
    }
}

pub fn parse_jid(address: &str) -> Result<Jid, String> {
    address.parse().map_err(|e| format!("not a WhatsApp address: {address}: {e}"))
}

async fn send(helper: &Helper, client: &Client, c: &Command) -> Result<(), String> {
    let to = parse_jid(&c.conversation)?;
    let mut text = wa::Message::default();
    text.conversation = Some(c.text.clone());
    let sent = client.send_message(to, text).await.map_err(|e| e.to_string())?;
    let sent_at = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let own = client.pn().map(|own| own.to_non_ad().to_string()).unwrap_or_default();
    let message = Message { conversation: c.conversation.clone(), id: sent.message_id.to_string(), sender: own, from_me: true, read: true, kind: "text".into(), text: c.text.clone(), sent_at, ..Message::default() };
    helper.output.emit(&Event { messages: vec![message], ..Event::update() });
    Ok(())
}

/// Also shows the senders that their messages were read, as WhatsApp's own apps do.
pub async fn mark_read(client: &Client, c: &Command) -> Result<(), String> {
    let mut by_sender: HashMap<(String, String), Vec<&str>> = HashMap::new();
    for m in &c.messages {
        let data = ServiceData::read(&m.service_data)?;
        by_sender.entry((data.chat, data.sender)).or_default().push(&m.id);
    }
    for ((chat, sender), ids) in by_sender {
        let (chat, sender) = (parse_jid(&chat)?, parse_jid(&sender)?);
        let sender = (chat.server == Server::Group).then_some(&sender);
        client.mark_as_read(&chat, sender, &ids).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The path of the message's file, fetched from WhatsApp the first time.
async fn download(helper: &Helper, client: &Client, c: &Command) -> Result<PathBuf, String> {
    let file = helper.folder.join("media").join(media_file_name(&c.conversation, &c.message_id));
    if file.exists() {
        return Ok(file);
    }
    let media = ServiceData::read(&c.service_data)?.media()?;
    let part = downloadable_part(&media).ok_or("This message has no file.")?;
    let bytes = client.download(part, DownloadLimits::default()).await.map_err(|e| match e {
        ClientDownloadError::ReferenceRejected(_) => "WhatsApp no longer has this file.".to_string(),
        other => other.to_string(),
    })?;
    let partial = file.with_extension("part");
    std::fs::write(&partial, bytes).and_then(|_| std::fs::rename(&partial, &file)).map_err(|e| e.to_string())?;
    Ok(file)
}

/// The photo, video, voice message, sticker or document in `media`.
pub fn downloadable_part(media: &wa::Message) -> Option<&dyn Downloadable> {
    let parts: [Option<&dyn Downloadable>; 5] = [
        media.image_message.as_option().map(|m| m as &dyn Downloadable),
        media.video_message.as_option().map(|m| m as &dyn Downloadable),
        media.audio_message.as_option().map(|m| m as &dyn Downloadable),
        media.sticker_message.as_option().map(|m| m as &dyn Downloadable),
        media.document_message.as_option().map(|m| m as &dyn Downloadable),
    ];
    parts.into_iter().flatten().next()
}

/// The message's ID comes from its sender, so the file is named by a hash instead.
pub fn media_file_name(conversation: &str, message_id: &str) -> String {
    Sha256::digest(format!("{conversation}\n{message_id}")).iter().map(|b| format!("{b:02x}")).collect()
}

async fn unlink(client: &Arc<Client>) -> Result<(), String> {
    match client.logout().await.deregistration {
        DeregistrationOutcome::Failed { source } => Err(format!("WhatsApp did not confirm the unlink: {source}")),
        _ => Ok(()),
    }
}
