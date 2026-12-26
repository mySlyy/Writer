//! The haven.v1 messages Writer sends and reads (slyy-haven contracts/haven.v1.schema.json): JSON-RPC 2.0, one
//! object per line. Writer only talks to Haven: Haven holds the user's grant, slyyd the model provider and its
//! credentials. The pipe and its thread are the app's.

use crate::json::{obj, s, Json};
use alloc::{format, string::String, vec};

pub const PROTOCOL: &str = "haven.v1";

/// Larger documents are not sent: Haven passes messages of up to 4 MiB to slyyd, and a revision this long is no edit.
pub const MAX_DOCUMENT: usize = 512 * 1024;

const SYSTEM: &str =
    "You revise Markdown documents. Apply the instruction to the document and reply with the complete \
revised Markdown only: no introduction, no explanation, no code fence around it. Keep the document's language, \
structure and formatting unless the instruction asks otherwise.";

/// A request as the line to write.
pub fn request(id: i64, method: &str, params: Json) -> String {
    let id = Json::Num(id as f64);
    obj([("jsonrpc", s("2.0")), ("id", id), ("method", s(method)), ("params", params)]).to_line() + "\n"
}

/// Whether Haven's answer to haven/initialize has Writer's major: "haven.v1" or "haven.v1.<n>" (spec 003 S4).
pub fn compatible(protocol: &str) -> bool {
    match protocol.strip_prefix(PROTOCOL) {
        Some("") => true,
        Some(rest) => rest.strip_prefix('.').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// HAVEN_SOCKET as a pipe on this computer ("name" or \\.\pipe\name). A separator would let Windows leave the
/// pipe namespace: \\.\pipe\..\UNC\host\... opens a pipe on another computer.
pub fn local_pipe(name: &str) -> Option<String> {
    let name = name.strip_prefix(r"\\.\pipe\").unwrap_or(name);
    let local = !name.contains(['\\', '/']) && !name.trim_matches('.').is_empty();
    local.then(|| format!(r"\\.\pipe\{name}"))
}

pub fn initialize(version: &str) -> Json {
    let app = obj([("name", s("Slyy Writer")), ("version", s(version))]);
    obj([("protocol", s(PROTOCOL)), ("app", app), ("capabilities", obj([]))])
}

/// The grant Writer needs: the "smart" model class.
pub fn grant() -> Json {
    obj([("classes", Json::Arr(vec![s("smart")]))])
}

/// chat/stream for revising `markdown` as `instruction` says.
pub fn revise(markdown: &str, instruction: &str) -> Json {
    let message = |role: &str, content: &str| obj([("role", s(role)), ("content", s(content))]);
    let user = format!("Instruction: {instruction}\n\nDocument:\n{markdown}");
    let messages = Json::Arr(vec![message("system", SYSTEM), message("user", &user)]);
    obj([("class", s("smart")), ("messages", messages), ("max_tokens", Json::Num(8192.0))])
}

pub fn cancel(stream: &str) -> Json {
    obj([("stream_id", s(stream))])
}

/// A line from Haven.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// The answer to request `id`: its result, or the error's code and message.
    Reply(i64, Result<Json, (i64, String)>),
    /// Streamed text; the last delta has the finish ("stop", "length", "cancelled" or "error", with a message).
    Delta {
        stream: String,
        text: String,
        finish: Option<String>,
        error: Option<String>,
    },
    /// The user allowed or refused a pending grant request in Haven.
    Decided {
        request: String,
        allowed: bool,
    },
    Other,
}

pub fn event(line: &str) -> Option<Event> {
    let v = Json::parse(line)?;
    let text = |v: &Json, k: &str| v.get(k).and_then(Json::str).map(String::from);
    let failure =
        |e: &Json| (e.get("code").and_then(Json::num).unwrap_or(0.0) as i64, text(e, "message").unwrap_or_default());
    if let Some(id) = v.get("id").and_then(Json::num) {
        let reply = match v.get("error") {
            Some(e) => Err(failure(e)),
            None => Ok(v.get("result").cloned().unwrap_or(Json::Null)),
        };
        return Some(Event::Reply(id as i64, reply));
    }
    let params = v.get("params").cloned().unwrap_or(Json::Null);
    Some(match v.get("method").and_then(Json::str) {
        Some("chat/delta") => Event::Delta {
            stream: text(&params, "stream_id")?,
            text: text(&params, "text").unwrap_or_default(),
            finish: text(&params, "finish"),
            error: params.get("error").map(|e| failure(e).1),
        },
        Some("grants/decided") => Event::Decided {
            request: text(&params, "request_id")?,
            allowed: params.get("allowed") == Some(&Json::Bool(true)),
        },
        _ => Event::Other,
    })
}

/// What an error from Haven means for the user.
pub fn explain(code: i64, message: &str) -> String {
    let plain = match code {
        -32001 => "This Slyy Haven speaks another protocol version.",
        -32003 => "Slyy Haven did not allow Writer to use AI. You can allow it in Haven.",
        -32004 => "Slyy Haven does not allow this.",
        -32005 => "The AI budget is used up.",
        -32007 => "Slyy Haven cannot reach slyyd.",
        -32008 => "Slyy Haven is not paired.",
        _ => return format!("Slyy Haven: {message}"),
    };
    String::from(plain)
}

/// The model's reply as the new text: a code fence around all of it taken off, line end as the original's.
pub fn revised(reply: &str, original: &str) -> String {
    let mut text = reply.trim();
    if let Some((info, body)) = text.strip_prefix("```").and_then(|t| t.split_once('\n')) {
        let inner = body.trim_end().strip_suffix("```");
        let markdown = matches!(info.trim(), "" | "markdown" | "md");
        if let Some(inner) = inner.filter(|i| markdown && !i.lines().any(|l| l.trim_start().starts_with("```"))) {
            text = inner.trim_end();
        }
    }
    let end = if original.ends_with('\n') { "\n" } else { "" };
    format!("{text}{end}")
}
