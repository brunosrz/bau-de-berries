//! Durable WebSocket delivery of the repository event log.
use crate::atproto_repo::{CommitEvent, commit_data_root, encode_commit_event, export_car};
use base64::{Engine, engine::general_purpose::STANDARD};
use cid::Cid;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use worker::{
    D1Type, DurableObject, Env, Request, Response, Result, State, WebSocket,
    WebSocketIncomingMessage, WebSocketPair, durable_object,
};

#[durable_object]
pub struct AtprotoFirehose {
    state: State,
    env: Env,
}

#[derive(Deserialize)]
struct Event {
    seq: i64,
    did: String,
    previous_rev: String,
    rev: String,
    commit_cid: String,
    previous_commit: Option<String>,
    operations_json: String,
    time: String,
}

#[derive(Deserialize)]
struct EventBlock {
    cid: String,
    bytes_base64: String,
}

fn failure(message: &str) -> worker::Error {
    worker::Error::RustError(message.to_owned())
}

fn frame(event: &Event, blocks: Vec<EventBlock>) -> Result<Vec<u8>> {
    let mut decoded = BTreeMap::new();
    for block in blocks {
        let cid: Cid = block
            .cid
            .parse()
            .map_err(|_| failure("Invalid block CID"))?;
        let bytes = STANDARD
            .decode(block.bytes_base64)
            .map_err(|_| failure("Invalid block bytes"))?;
        decoded.insert(cid, bytes);
    }
    let commit: Cid = event
        .commit_cid
        .parse()
        .map_err(|_| failure("Invalid commit CID"))?;
    let car = export_car(commit, &decoded).map_err(|e| failure(&e.to_string()))?;
    let previous_root = event
        .previous_commit
        .as_ref()
        .map(|value| {
            let bytes = STANDARD
                .decode(value)
                .map_err(|_| failure("Invalid previous commit"))?;
            commit_data_root(&bytes).map_err(|e| failure(&e.to_string()))
        })
        .transpose()?;
    let operations =
        serde_json::from_str(&event.operations_json).map_err(|_| failure("Invalid operations"))?;
    encode_commit_event(CommitEvent {
        seq: event.seq,
        did: &event.did,
        commit,
        rev: &event.rev,
        previous_rev: (!event.previous_rev.is_empty()).then_some(event.previous_rev.as_str()),
        previous_root,
        blocks: &car,
        operations: &operations,
        time: &event.time,
    })
    .map_err(|e| failure(&e.to_string()))
}

impl AtprotoFirehose {
    async fn latest_seq(&self) -> Result<i64> {
        #[derive(Deserialize)]
        struct Seq {
            seq: i64,
        }
        Ok(self
            .env
            .d1("DB")?
            .prepare("SELECT COALESCE(MAX(seq), 0) AS seq FROM atproto_repo_events")
            .first::<Seq>(None)
            .await?
            .map_or(0, |r| r.seq))
    }

    async fn pump(&self) -> Result<()> {
        let sockets = self.state.get_websockets();
        let mut cursors = Vec::new();
        for socket in sockets {
            if let Some(cursor) = socket
                .deserialize_attachment::<Value>()?
                .and_then(|v| v.as_i64())
            {
                cursors.push((socket, cursor));
            }
        }
        if cursors.is_empty() {
            return Ok(());
        }
        let minimum = cursors.iter().map(|(_, cursor)| *cursor).min().unwrap_or(0);
        let db = self.env.d1("DB")?;
        let events = db.prepare("SELECT e.seq, a.atproto_did AS did, e.previous_rev, e.rev, e.commit_cid, p.commit_bytes AS previous_commit, e.operations_json, strftime('%Y-%m-%dT%H:%M:%fZ', e.created_at) AS time FROM atproto_repo_events e JOIN forum_accounts a ON a.id = e.account_id LEFT JOIN atproto_repo_events p ON p.account_id = e.account_id AND p.rev = e.previous_rev WHERE e.seq > ?1 AND a.status = 'active' AND EXISTS (SELECT 1 FROM atproto_repo_event_blocks b WHERE b.event_seq = e.seq) ORDER BY e.seq LIMIT 25")
            .bind_refs([&D1Type::Text(&minimum.to_string())])?.all().await?.results::<Event>()?;
        for event in events {
            let blocks = db.prepare("SELECT b.cid, b.bytes_base64 FROM atproto_repo_event_blocks eb JOIN atproto_repo_blocks b ON b.cid = eb.cid WHERE eb.event_seq = ?1")
                .bind_refs([&D1Type::Text(&event.seq.to_string())])?.all().await?.results::<EventBlock>()?;
            let message = frame(&event, blocks)?;
            for (socket, cursor) in &mut cursors {
                if event.seq > *cursor {
                    if socket.send_with_bytes(&message).is_err() {
                        continue;
                    }
                    *cursor = event.seq;
                    socket.serialize_attachment(*cursor)?;
                }
            }
        }
        Ok(())
    }
    async fn latest_label_seq(&self) -> Result<i64> {
        #[derive(Deserialize)]
        struct Seq {
            seq: i64,
        }
        Ok(self
            .env
            .d1("DB")?
            .prepare("SELECT COALESCE(MAX(seq),0) AS seq FROM atproto_label_events")
            .first::<Seq>(None)
            .await?
            .map_or(0, |r| r.seq))
    }

    async fn pump_labels(&self) -> Result<()> {
        let mut sockets = Vec::new();
        for socket in self.state.get_websockets() {
            if let Some(value) = socket.deserialize_attachment::<Value>()? {
                if let Some(seq) = value.get("labelCursor").and_then(Value::as_i64) {
                    sockets.push((socket, seq));
                }
            }
        }
        let Some(minimum) = sockets.iter().map(|(_, seq)| *seq).min() else {
            return Ok(());
        };
        #[derive(Deserialize)]
        struct Label {
            seq: i64,
            label_json: String,
        }
        let labels=self.env.d1("DB")?.prepare("SELECT e.seq,e.label_json FROM atproto_label_events e WHERE e.seq>?1 AND NOT EXISTS (SELECT 1 FROM atproto_label_events n WHERE n.uri=e.uri AND n.val=e.val AND n.seq>e.seq) ORDER BY e.seq LIMIT 100")
            .bind_refs([&D1Type::Text(&minimum.to_string())])?.all().await?.results::<Label>()?;
        for label in labels {
            let value: Value = serde_json::from_str(&label.label_json)
                .map_err(|_| failure("Invalid stored label"))?;
            let signature = value["sig"]["$bytes"]
                .as_str()
                .ok_or_else(|| failure("Invalid label signature"))?;
            let mut ipld =
                crate::atproto_data::json_to_ipld(&value).map_err(|e| failure(&e.to_string()))?;
            let ipld_core::ipld::Ipld::Map(ref mut fields) = ipld else {
                return Err(failure("Invalid label"));
            };
            let bytes = STANDARD
                .decode(signature)
                .map_err(|_| failure("Invalid label signature"))?;
            fields.insert("sig".into(), ipld_core::ipld::Ipld::Bytes(bytes));
            let body = ipld_core::ipld::Ipld::Map(BTreeMap::from([
                (
                    "seq".into(),
                    ipld_core::ipld::Ipld::Integer(i128::from(label.seq)),
                ),
                ("labels".into(), ipld_core::ipld::Ipld::List(vec![ipld])),
            ]));
            let frame = crate::atproto_repo::encode_stream_message("labels", &body)
                .map_err(|e| failure(&e.to_string()))?;
            for (socket, cursor) in &mut sockets {
                if label.seq > *cursor && socket.send_with_bytes(&frame).is_ok() {
                    *cursor = label.seq;
                    socket.serialize_attachment(serde_json::json!({"labelCursor":*cursor}))?;
                }
            }
        }
        Ok(())
    }
}

impl DurableObject for AtprotoFirehose {
    fn new(state: State, env: Env) -> Self {
        Self { state, env }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        if request.headers().get("Upgrade")?.as_deref() != Some("websocket") {
            return Response::error("WebSocket upgrade required", 426);
        }
        let cursor = request
            .url()?
            .query_pairs()
            .find(|(key, _)| key == "cursor")
            .map(|(_, value)| value.parse::<i64>())
            .transpose()
            .map_err(|_| failure("Invalid cursor"))?;
        let labels = request.url()?.path().ends_with("subscribeLabels");
        let latest = if labels {
            self.latest_label_seq().await?
        } else {
            self.latest_seq().await?
        };
        let cursor = cursor.unwrap_or(if labels { 0 } else { latest });
        if cursor < 0 || cursor > latest {
            return Response::error("FutureCursor", 400);
        }
        let pair = WebSocketPair::new()?;
        self.state.accept_web_socket(&pair.server);
        if labels {
            pair.server
                .serialize_attachment(serde_json::json!({"labelCursor":cursor}))?;
        } else {
            pair.server.serialize_attachment(cursor)?;
        }
        self.state.storage().set_alarm(1000_i64).await?;
        Response::from_websocket(pair.client)
    }

    async fn alarm(&self) -> Result<Response> {
        self.pump().await?;
        self.pump_labels().await?;
        if !self.state.get_websockets().is_empty() {
            self.state.storage().set_alarm(1000_i64).await?;
        }
        Response::ok("ok")
    }

    async fn websocket_message(
        &self,
        ws: WebSocket,
        _message: WebSocketIncomingMessage,
    ) -> Result<()> {
        ws.close(Some(1008), Some("Read-only stream"))
    }

    async fn websocket_close(
        &self,
        _ws: WebSocket,
        _code: usize,
        _reason: String,
        _clean: bool,
    ) -> Result<()> {
        Ok(())
    }

    async fn websocket_error(&self, _ws: WebSocket, _error: worker::Error) -> Result<()> {
        Ok(())
    }
}

/// Pass the public upgrade to the single stream coordinator for this environment.
pub async fn subscribe(request: Request, env: &Env) -> Result<Response> {
    env.durable_object("ATPROTO_FIREHOSE")?
        .get_by_name("repository-stream")?
        .fetch_with_request(request)
        .await
}

/// A separate coordinator isolates label subscribers from repository subscribers.
pub async fn subscribe_labels(request: Request, env: &Env) -> Result<Response> {
    env.durable_object("ATPROTO_FIREHOSE")?
        .get_by_name("label-stream")?
        .fetch_with_request(request)
        .await
}
