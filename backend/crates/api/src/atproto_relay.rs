//! Durable relay ingestion. Events are hints; only independently verified snapshots are indexed.
use ipld_core::ipld::Ipld;
use std::io::Cursor;

#[derive(Debug, PartialEq)]
struct Hint {
    seq: i64,
    did: Option<String>,
}

fn decode_hint(bytes: &[u8]) -> Option<Hint> {
    if bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mut cursor = Cursor::new(bytes);
    let header: Ipld = serde_ipld_dagcbor::de::from_reader_once(&mut cursor).ok()?;
    let Ipld::Map(header) = header else {
        return None;
    };
    let Ipld::Integer(op) = header.get("op")? else {
        return None;
    };
    if *op != 1 {
        return None;
    }
    let Ipld::String(kind) = header.get("t")? else {
        return None;
    };
    let body: Ipld = serde_ipld_dagcbor::from_slice(&bytes[cursor.position() as usize..]).ok()?;
    let Ipld::Map(body) = body else { return None };
    let Ipld::Integer(seq) = body.get("seq")? else {
        return None;
    };
    let seq = i64::try_from(*seq).ok().filter(|s| *s >= 0)?;
    let did = if matches!(
        kind.as_str(),
        "#commit" | "#sync" | "#identity" | "#account"
    ) {
        match body.get("did") {
            Some(Ipld::String(did)) if did.len() <= 2048 && did.starts_with("did:") => {
                Some(did.clone())
            }
            _ => return None,
        }
    } else {
        None
    };
    Some(Hint { seq, did })
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn replay(env: &worker::Env) -> worker::Result<()> {
    use futures_util::{
        StreamExt,
        future::{Either, select},
    };
    use worker::{D1Type, Delay, WebSocket, WebsocketEvent};
    let Ok(config) = env.var("ATPROTO_DISCOVERY_RELAY_URL") else {
        return Ok(());
    };
    let Some(mut url) = crate::atproto_oauth::public_https_url(&config.to_string()) else {
        return Err(worker::Error::RustError("Invalid relay URL".into()));
    };
    if url.path() != "/" || url.query().is_some() {
        return Err(worker::Error::RustError(
            "Relay must be an HTTPS origin".into(),
        ));
    }
    let relay = url.origin().ascii_serialization();
    let db = env.d1("DB")?;
    let row = db
        .prepare("SELECT seq FROM atproto_relay_cursors WHERE relay=?1")
        .bind_refs([&D1Type::Text(&relay)])?
        .first::<serde_json::Value>(None)
        .await?;
    url.set_path("/xrpc/com.atproto.sync.subscribeRepos");
    if let Some(seq) = row.as_ref().and_then(|r| r["seq"].as_i64()) {
        url.query_pairs_mut()
            .append_pair("cursor", &seq.to_string());
    }
    let socket = WebSocket::connect(url).await?;
    socket.accept()?;
    let mut events = socket.events()?;
    let deadline = Box::pin(Delay::from(std::time::Duration::from_secs(45)));
    let mut deadline = deadline;
    let mut dids = std::collections::BTreeSet::new();
    let mut last_seq: Option<i64> = None;
    for index in 0..2000 {
        let event = match select(Box::pin(events.next()), deadline).await {
            Either::Left((event, remaining)) => {
                deadline = remaining;
                event
            }
            Either::Right(_) => break,
        };
        let Some(event) = event else { break };
        match event? {
            WebsocketEvent::Close(_) => break,
            WebsocketEvent::Message(message) => {
                let Some(bytes) = message.bytes() else {
                    continue;
                };
                let Some(hint) = decode_hint(&bytes) else {
                    continue;
                };
                if let Some(did) = hint.did.filter(|did| {
                    crate::worker_entry::atproto_federation::document_url(did).is_some()
                }) {
                    dids.insert(did);
                }
                last_seq = Some(last_seq.map_or(hint.seq, |seq| seq.max(hint.seq)));
                if index % 25 == 24 {
                    persist_batch(&db, &relay, &mut dids, &mut last_seq).await?;
                }
            }
        }
    }
    persist_batch(&db, &relay, &mut dids, &mut last_seq).await?;
    socket.close(Some(1000), Some("Replay window completed"))?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn persist_batch(
    db: &worker::D1Database,
    relay: &str,
    dids: &mut std::collections::BTreeSet<String>,
    last_seq: &mut Option<i64>,
) -> worker::Result<()> {
    use worker::D1Type;
    let Some(seq) = *last_seq else { return Ok(()) };
    let encoded =
        serde_json::to_string(dids).map_err(|e| worker::Error::RustError(e.to_string()))?;
    db.batch(vec![
        db.prepare("INSERT OR IGNORE INTO atproto_discovery_queue(did) SELECT value FROM json_each(?1) WHERE NOT EXISTS (SELECT 1 FROM forum_accounts WHERE atproto_did=value)")
            .bind_refs([&D1Type::Text(&encoded)])?,
        db.prepare("INSERT INTO atproto_relay_cursors(relay,seq) VALUES (?1,?2) ON CONFLICT(relay) DO UPDATE SET seq=MAX(seq,excluded.seq)")
            .bind_refs([&D1Type::Text(relay), &D1Type::Text(&seq.to_string())])?,
    ]).await?;
    dids.clear();
    *last_seq = None;
    Ok(())
}

/// A single durable coordinator per environment keeps reconnecting to the relay.
/// The cron trigger restores the alarm after an interrupted deployment.
#[cfg(target_arch = "wasm32")]
#[worker::durable_object]
pub struct AtprotoRelayConsumer {
    state: worker::State,
    env: worker::Env,
}

#[cfg(target_arch = "wasm32")]
impl worker::DurableObject for AtprotoRelayConsumer {
    fn new(state: worker::State, env: worker::Env) -> Self {
        Self { state, env }
    }

    async fn fetch(&self, request: worker::Request) -> worker::Result<worker::Response> {
        if request.url()?.path() == "/probe" {
            return worker::Response::ok("AtprotoRelayConsumer");
        }
        if request.url()?.path() == "/import" {
            self.state.storage().put("mode", "import").await?;
        }
        if self.state.storage().get_alarm().await?.is_none() {
            self.state.storage().set_alarm(1000_i64).await?;
        }
        worker::Response::ok("Relay consumer scheduled")
    }

    async fn alarm(&self) -> worker::Result<worker::Response> {
        // Stop consuming when the relay secret is removed on a deployment.
        if self.env.var("ATPROTO_DISCOVERY_RELAY_URL").is_err() {
            return worker::Response::ok("Relay consumer disabled");
        }
        // Schedule the next attempt before opening the socket so a process failure
        // cannot permanently stop ingestion. The cursor advances only with queued DIDs.
        self.state.storage().set_alarm(60_000_i64).await?;
        let importing =
            self.state.storage().get::<String>("mode").await?.as_deref() == Some("import");
        if importing {
            let mut processed = 0;
            {
                // Each lease is atomic in D1. Limit parallel CAR downloads and
                // verification so a single alarm stays within Worker limits.
                let results = futures_util::future::join_all((0..4).map(|_| {
                    crate::worker_entry::atproto_federation::import_discovered(&self.env)
                }))
                .await;
                let mut active = 0;
                for result in results {
                    match result {
                        Ok(true) => active += 1,
                        Ok(false) => (),
                        Err(error) => worker::console_error!("Repository import failed: {}", error),
                    }
                }
                processed += active;
            }
            self.state
                .storage()
                .set_alarm(if processed == 0 { 10_000_i64 } else { 1000_i64 })
                .await?;
        } else {
            match replay(&self.env).await {
                Ok(()) => self.state.storage().set_alarm(1000_i64).await?,
                Err(error) => worker::console_error!("Relay consumer failed: {}", error),
            }
        }
        worker::Response::ok("Relay window completed")
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn ensure_running(env: &worker::Env) -> worker::Result<()> {
    let Ok(config) = env.var("ATPROTO_DISCOVERY_RELAY_URL") else {
        return Ok(());
    };
    if crate::atproto_oauth::public_https_url(&config.to_string()).is_none() {
        return Err(worker::Error::RustError("Invalid relay URL".into()));
    }
    let namespace = env.durable_object("ATPROTO_RELAY")?;
    for (name, path) in [
        ("discovery-relay", "/start"),
        ("discovery-importer", "/import"),
    ] {
        let stub = namespace.get_by_name(name)?;
        let response = stub
            .fetch_with_request(worker::Request::new(
                &format!("https://relay.internal{path}"),
                worker::Method::Get,
            )?)
            .await?;
        if response.status_code() != 200 {
            return Err(worker::Error::RustError(
                "Could not schedule relay consumer".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_sequenced_binary_hints() {
        let header = serde_json::json!({"op":1,"t":"#commit"});
        let body = serde_json::json!({"seq":42,"did":"did:plc:example"});
        let mut bytes = serde_ipld_dagcbor::to_vec(&header).unwrap();
        bytes.extend(serde_ipld_dagcbor::to_vec(&body).unwrap());
        assert_eq!(
            decode_hint(&bytes),
            Some(Hint {
                seq: 42,
                did: Some("did:plc:example".into())
            })
        );
        assert!(decode_hint(&bytes[..bytes.len() - 1]).is_none());
        assert!(decode_hint(&vec![0; 2 * 1024 * 1024 + 1]).is_none());
    }

    #[test]
    fn unknown_events_advance_without_trusting_payload() {
        let mut bytes =
            serde_ipld_dagcbor::to_vec(&serde_json::json!({"op":1,"t":"#future"})).unwrap();
        bytes.extend(
            serde_ipld_dagcbor::to_vec(&serde_json::json!({"seq":9,"did":"did:plc:example"}))
                .unwrap(),
        );
        assert_eq!(decode_hint(&bytes), Some(Hint { seq: 9, did: None }));
    }
}
