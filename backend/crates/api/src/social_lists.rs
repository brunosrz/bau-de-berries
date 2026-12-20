//! Hydrate list and starter-pack views directly from signed repository records.
use super::{atproto_session_from_token, bearer_token};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Record {
    uri: String,
    cid: String,
    value_json: String,
    did: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    indexed_at: String,
    item_count: i64,
}

fn creator(r: &Record) -> Value {
    let mut v = json!({"did":r.did,"handle":format!("{}.social.baudeberries.com",r.handle),"displayName":r.display_name});
    if let Some(avatar) = &r.avatar_url {
        v["avatar"] = json!(avatar);
    }
    v
}

fn view(r: &Record, detailed: bool) -> Value {
    let value: Value = serde_json::from_str(&r.value_json).unwrap_or(Value::Null);
    if value["$type"] == "app.bsky.graph.starterpack" {
        let mut v = json!({"uri":r.uri,"cid":r.cid,"record":value,"creator":creator(r),"indexedAt":r.indexed_at});
        if detailed {
            v["listItemCount"] = json!(r.item_count);
        }
        return v;
    }
    let mut v = json!({"uri":r.uri,"cid":r.cid,"name":value["name"],"purpose":value["purpose"]});
    if detailed {
        v["creator"] = creator(r);
        v["indexedAt"] = json!(r.indexed_at);
        v["listItemCount"] = json!(r.item_count);
        for key in ["description", "descriptionFacets"] {
            if let Some(val) = value.get(key) {
                v[key] = val.clone();
            }
        }
    }
    v
}

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

/// Hydrate private relationships only for the authenticated viewer.
pub(super) async fn attach_profile_viewer(
    env: &Env,
    viewer: &str,
    profile: &mut Value,
) -> Result<()> {
    let Some(did) = profile["did"].as_str() else {
        return Ok(());
    };
    let state = env.d1("DB")?.prepare("SELECT
      EXISTS(SELECT 1 FROM atproto_actor_mutes m WHERE m.account_id=?1 AND m.target_did=?2 AND m.only_reposts=0 AND m.only_quoteposts=0)
       OR EXISTS(SELECT 1 FROM atproto_effective_mutes m JOIN forum_accounts a ON a.id=m.target_account_id WHERE m.actor_account_id=?1 AND a.atproto_did=?2) AS muted,
      COALESCE((SELECT only_reposts FROM atproto_actor_mutes WHERE account_id=?1 AND target_did=?2),0) AS reposts,
      COALESCE((SELECT only_quoteposts FROM atproto_actor_mutes WHERE account_id=?1 AND target_did=?2),0) AS quotes,
      EXISTS(SELECT 1 FROM atproto_public_blocks b WHERE b.actor_did=?2 AND b.target_did=a.atproto_did) AS blocked_by,
      (SELECT uri FROM atproto_public_graph_records g WHERE g.actor_did=a.atproto_did AND g.target_did=?2 AND g.collection='app.bsky.graph.block' LIMIT 1) AS blocking,
      (SELECT uri FROM atproto_public_graph_records g WHERE g.actor_did=a.atproto_did AND g.target_did=?2 AND g.collection='app.bsky.graph.follow' LIMIT 1) AS following,
      (SELECT uri FROM atproto_public_graph_records g WHERE g.actor_did=?2 AND g.target_did=a.atproto_did AND g.collection='app.bsky.graph.follow' LIMIT 1) AS followed_by
      FROM forum_accounts a WHERE a.id=?1 AND a.status='active'")
      .bind_refs([&D1Type::Text(viewer), &D1Type::Text(did)])?.first::<Value>(None).await?;
    if let Some(s) = state {
        let muted = s["muted"].as_i64() == Some(1);
        let mut state = json!({"muted":muted,"mutedOnlyReposts":!muted && s["reposts"].as_i64()==Some(1),
          "mutedOnlyQuoteposts":!muted && s["quotes"].as_i64()==Some(1),"blockedBy":s["blocked_by"].as_i64()==Some(1)});
        for (source, target) in [
            ("blocking", "blocking"),
            ("following", "following"),
            ("followed_by", "followedBy"),
        ] {
            if let Some(value) = s[source].as_str() {
                state[target] = json!(value);
            }
        }
        profile["viewer"] = state;
    }
    Ok(())
}

pub(super) async fn set_actor_mute(
    db: &worker::D1Database,
    account: &str,
    did: &str,
    scope: Option<(bool, bool)>,
) -> Result<()> {
    match scope {
        Some((reposts, quotes)) => {
            db.prepare("INSERT INTO atproto_actor_mutes(account_id,target_did,only_reposts,only_quoteposts)
                VALUES (?1,?2,?3,?4) ON CONFLICT(account_id,target_did) DO UPDATE SET
                only_reposts=excluded.only_reposts,only_quoteposts=excluded.only_quoteposts")
                .bind_refs([&D1Type::Text(account), &D1Type::Text(did), &D1Type::Integer(i32::from(reposts)), &D1Type::Integer(i32::from(quotes))])?
                .run().await?;
        }
        None => {
            db.prepare("DELETE FROM atproto_actor_mutes WHERE account_id=?1 AND target_did=?2")
                .bind_refs([&D1Type::Text(account), &D1Type::Text(did)])?
                .run()
                .await?;
        }
    }
    Ok(())
}

pub(super) async fn mute_actor(mut request: Request, env: &Env, enabled: bool) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "POST, OPTIONS");
    }
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let Some(token) = bearer_token(&request)? else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await? else {
        return error("InvalidToken", 401);
    };
    if actor.status != "active" {
        return error("AccountTakedown", 403);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return error("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(identifier) = input["actor"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 2048)
    else {
        return error("InvalidRequest", 400);
    };
    let mut reposts = false;
    let mut quotes = false;
    if enabled {
        for (key, value) in [
            ("onlyReposts", &mut reposts),
            ("onlyQuoteposts", &mut quotes),
        ] {
            if let Some(v) = input.get(key) {
                let Some(b) = v.as_bool() else {
                    return error("InvalidRequest", 400);
                };
                *value = b;
            }
        }
    }
    let db = env.d1("DB")?;
    let did = db.prepare("SELECT did FROM atproto_public_actors WHERE did=?1 OR handle=?1 OR id=?1 OR id IN (SELECT id FROM forum_accounts WHERE handle=?1) LIMIT 1")
        .bind_refs([&D1Type::Text(identifier)])?.first::<String>(Some("did")).await?;
    let Some(did) = did else {
        return error("ActorNotFound", 400);
    };
    if did == actor.atproto_did {
        return error("CannotMuteSelf", 400);
    }
    set_actor_mute(
        &db,
        &actor.account_id,
        &did,
        enabled.then_some((reposts, quotes)),
    )
    .await?;
    let mut response = super::api_cors_response(Response::empty()?, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

async fn records(
    env: &Env,
    collection: &str,
    uri: &str,
    actor: &str,
    after: &str,
    limit: i32,
) -> Result<Vec<Record>> {
    search_records(env, collection, uri, actor, after, limit, "").await
}

async fn search_records(
    env: &Env,
    collection: &str,
    uri: &str,
    actor: &str,
    after: &str,
    limit: i32,
    query: &str,
) -> Result<Vec<Record>> {
    let sql = "WITH records AS (
        SELECT 'at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey AS uri,
          r.cid, r.value_json, a.atproto_did AS did, a.handle, a.display_name, a.avatar_url,
          COALESCE(json_extract(r.value_json, '$.createdAt'), strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at)) AS indexed_at
        FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id = r.account_id
        WHERE r.collection = ?1 AND a.status = 'active'
          AND (?2 = '' OR ('at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey) = ?2)
          AND (?3 = '' OR a.atproto_did = ?3 OR a.handle = ?3 OR a.handle || '.social.baudeberries.com' = ?3)
          AND (?6 = '' OR instr(lower(COALESCE(json_extract(r.value_json,'$.name'),'') || ' ' || COALESCE(json_extract(r.value_json,'$.description'),'')),lower(?6))>0)
    ) SELECT r.*, (SELECT COUNT(DISTINCT json_extract(i.value_json, '$.subject')) FROM atproto_visible_repo_records i
        WHERE i.collection = 'app.bsky.graph.listitem' AND json_extract(i.value_json, '$.list') =
          CASE WHEN ?1 = 'app.bsky.graph.starterpack' THEN json_extract(r.value_json,'$.list') ELSE r.uri END
          AND ('at://' || r.did || '/app.bsky.graph.list/') = substr(json_extract(i.value_json,'$.list'),1,length('at://' || r.did || '/app.bsky.graph.list/'))
        ) AS item_count FROM records r WHERE (?4 = '' OR r.uri > ?4) ORDER BY r.uri LIMIT ?5";
    env.d1("DB")?
        .prepare(sql)
        .bind_refs([
            &D1Type::Text(collection),
            &D1Type::Text(uri),
            &D1Type::Text(actor),
            &D1Type::Text(after),
            &D1Type::Integer(limit),
            &D1Type::Text(query),
        ])?
        .all()
        .await?
        .results::<Record>()
}

pub(super) async fn mute(request: Request, env: &Env, enabled: bool) -> Result<Response> {
    mute_for_account(request, env, enabled, None).await
}

pub(super) async fn mute_for_account(
    mut request: Request,
    env: &Env,
    enabled: bool,
    account: Option<&str>,
) -> Result<Response> {
    if request.method() != Method::Post {
        return error("MethodNotAllowed", 405);
    }
    let account_id = if let Some(id) = account {
        id.to_owned()
    } else {
        let Some(token) = bearer_token(&request)? else {
            return error("AuthenticationRequired", 401);
        };
        let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" {
            return error("AccountTakedown", 403);
        }
        actor.account_id
    };
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return error("RateLimitExceeded", 429);
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 4096 {
        return error("InvalidRequest", 400);
    }
    let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
        return error("InvalidRequest", 400);
    };
    let Some(uri) = input["list"].as_str().filter(|v| {
        crate::atproto_data::parse_at_uri(v).is_ok_and(|u| u.collection == "app.bsky.graph.list")
    }) else {
        return error("InvalidRequest", 400);
    };
    let db = env.d1("DB")?;
    if enabled {
        let Some(list) = records(env, "app.bsky.graph.list", uri, "", "", 1)
            .await?
            .into_iter()
            .next()
        else {
            return error("ListNotFound", 400);
        };
        let value: Value = serde_json::from_str(&list.value_json).unwrap_or(Value::Null);
        if value["purpose"] != "app.bsky.graph.defs#modlist" {
            return error("InvalidRequest", 400);
        }
        db.prepare("INSERT OR IGNORE INTO atproto_list_mutes (account_id,list_uri) VALUES (?1,?2)")
            .bind_refs([&D1Type::Text(&account_id), &D1Type::Text(uri)])?
            .run()
            .await?;
    } else {
        db.prepare("DELETE FROM atproto_list_mutes WHERE account_id=?1 AND list_uri=?2")
            .bind_refs([&D1Type::Text(&account_id), &D1Type::Text(uri)])?
            .run()
            .await?;
    }
    Ok(Response::empty()?.with_status(200))
}

async fn moderated_lists(
    env: &Env,
    actor: &str,
    blocks: bool,
    after: &str,
    limit: i32,
) -> Result<Value> {
    let sql = "WITH lists AS (
        SELECT 'at://' || a.atproto_did || '/app.bsky.graph.list/' || r.rkey AS uri,
        r.cid,r.value_json,a.atproto_did AS did,a.handle,a.display_name,a.avatar_url,
        COALESCE(json_extract(r.value_json,'$.createdAt'),strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at)) AS indexed_at
        FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
        WHERE r.collection='app.bsky.graph.list' AND a.status='active'
    ) SELECT *,0 AS item_count FROM lists WHERE uri>?3 AND
       ((?2=0 AND uri IN (SELECT list_uri FROM atproto_list_mutes WHERE account_id=?1))
        OR (?2=1 AND uri IN (SELECT json_extract(value_json,'$.subject') FROM atproto_visible_repo_records
            WHERE account_id=?1 AND collection='app.bsky.graph.listblock'))) ORDER BY uri LIMIT ?4";
    let rows = env
        .d1("DB")?
        .prepare(sql)
        .bind_refs([
            &D1Type::Text(actor),
            &D1Type::Integer(i32::from(blocks)),
            &D1Type::Text(after),
            &D1Type::Integer(limit + 1),
        ])?
        .all()
        .await?
        .results::<Record>()?;
    let more = rows.len() > limit as usize;
    let items: Vec<_> = rows
        .iter()
        .take(limit as usize)
        .map(|r| view(r, true))
        .collect();
    let cursor = if more {
        rows.get(limit as usize - 1).map(|r| r.uri.clone())
    } else {
        None
    };
    Ok(json!({"lists":items,"cursor":cursor}))
}

pub(super) async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let viewer = if let Some(token) = bearer_token(&request)? {
        let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        Some(session.account_id)
    } else {
        None
    };
    handle_for_viewer(request, env, method, viewer.as_deref()).await
}

/// Reutiliza a mesma leitura para sessões do site e clientes do protocolo.
pub(super) async fn handle_for_viewer(
    request: Request,
    env: &Env,
    method: &str,
    viewer: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let pairs: Vec<(String, String)> = request.url()?.query_pairs().into_owned().collect();
    let params: BTreeMap<_, _> = pairs.iter().cloned().collect();
    let limit = params
        .get("limit")
        .map_or(Some(50), |v| v.parse::<i32>().ok())
        .filter(|v| (1..=100).contains(v));
    let Some(limit) = limit else {
        return error("InvalidRequest", 400);
    };
    let after = params.get("cursor").map_or("", String::as_str);
    if after.len() > 2048 {
        return error("InvalidRequest", 400);
    }
    let result = match method {
        "searchStarterPacks" | "searchStarterPacksV2" | "searchStarterPacksSkeleton" => {
            let Some(query) = params
                .get("q")
                .filter(|q| !q.trim().is_empty() && q.len() <= 1000)
            else {
                return error("InvalidRequest", 400);
            };
            let mut rows = search_records(
                env,
                "app.bsky.graph.starterpack",
                "",
                "",
                after,
                limit + 1,
                query,
            )
            .await?;
            let more = rows.len() > limit as usize;
            rows.truncate(limit as usize);
            let cursor = more.then(|| rows.last().map(|r| r.uri.clone())).flatten();
            let packs: Vec<_> = rows
                .iter()
                .map(|r| {
                    if method == "searchStarterPacksSkeleton" {
                        json!({"uri":r.uri})
                    } else {
                        view(r, false)
                    }
                })
                .collect();
            json!({"starterPacks":packs,"cursor":cursor})
        }
        "getListsWithMembership" | "getStarterPacksWithMembership" => {
            let Some(viewer) = viewer else {
                return error("AuthenticationRequired", 401);
            };
            let Some(actor) = params
                .get("actor")
                .filter(|s| !s.is_empty() && s.len() <= 320)
            else {
                return error("InvalidRequest", 400);
            };
            let db = env.d1("DB")?;
            #[derive(Deserialize)]
            struct Person {
                atproto_did: String,
                handle: String,
                display_name: String,
                avatar_url: Option<String>,
            }
            let target=db.prepare("SELECT atproto_did,handle,display_name,avatar_url FROM forum_accounts WHERE status='active' AND (atproto_did=?1 OR handle=?2) LIMIT 1")
                .bind_refs([&D1Type::Text(actor),&D1Type::Text(actor.strip_suffix(".social.baudeberries.com").unwrap_or(actor))])?
                .first::<Person>(None).await?;
            let Some(target) = target else {
                return error("ActorNotFound", 400);
            };
            let owner = db
                .prepare("SELECT atproto_did FROM forum_accounts WHERE id=?1")
                .bind_refs([&D1Type::Text(viewer)])?
                .first::<String>(Some("atproto_did"))
                .await?
                .ok_or_else(|| worker::Error::RustError("Missing account DID".into()))?;
            let pack = method == "getStarterPacksWithMembership";
            let collection = if pack {
                "app.bsky.graph.starterpack"
            } else {
                "app.bsky.graph.list"
            };
            let purposes: Vec<_> = pairs
                .iter()
                .filter(|(k, _)| k == "purposes")
                .map(|(_, v)| v.as_str())
                .collect();
            let mut position = after.to_owned();
            let mut entries = Vec::new();
            let mut last = None;
            let mut more = false;
            loop {
                let rows = records(env, collection, "", &owner, &position, 101).await?;
                if rows.is_empty() {
                    break;
                }
                let count = rows.len();
                for row in rows {
                    position = row.uri.clone();
                    let v = view(&row, true);
                    if !pack
                        && (v["purpose"] == "app.bsky.graph.defs#referencelist"
                            || (!purposes.is_empty()
                                && !purposes
                                    .iter()
                                    .any(|p| v["purpose"] == format!("app.bsky.graph.defs#{p}"))))
                    {
                        continue;
                    }
                    if entries.len() >= limit as usize {
                        more = true;
                        break;
                    }
                    let list = if pack {
                        serde_json::from_str::<Value>(&row.value_json)
                            .ok()
                            .and_then(|v| v["list"].as_str().map(str::to_owned))
                            .unwrap_or_default()
                    } else {
                        row.uri.clone()
                    };
                    let item=db.prepare("SELECT 'at://' || a.atproto_did || '/app.bsky.graph.listitem/' || r.rkey AS uri FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE a.atproto_did=?1 AND r.collection='app.bsky.graph.listitem' AND json_extract(r.value_json,'$.list')=?2 AND json_extract(r.value_json,'$.subject')=?3 ORDER BY r.rkey LIMIT 1")
                        .bind_refs([&D1Type::Text(&owner),&D1Type::Text(&list),&D1Type::Text(&target.atproto_did)])?
                        .first::<String>(Some("uri")).await?;
                    let mut entry = if pack {
                        json!({"starterPack":v})
                    } else {
                        json!({"list":v})
                    };
                    if let Some(uri) = item {
                        let mut subject = json!({"did":target.atproto_did,"handle":format!("{}.social.baudeberries.com",target.handle),"displayName":target.display_name});
                        if let Some(avatar) = &target.avatar_url {
                            subject["avatar"] = json!(avatar);
                        }
                        entry["listItem"] = json!({"uri":uri,"subject":subject});
                    }
                    last = Some(row.uri);
                    entries.push(entry);
                }
                if more || count < 101 {
                    break;
                }
            }
            let cursor = if more { last } else { None };
            if pack {
                json!({"starterPacksWithMembership":entries,"cursor":cursor})
            } else {
                json!({"listsWithMembership":entries,"cursor":cursor})
            }
        }
        "getListMutes" | "getListBlocks" => {
            let Some(viewer) = viewer else {
                return error("AuthenticationRequired", 401);
            };
            moderated_lists(env, viewer, method == "getListBlocks", after, limit).await?
        }
        "getLists" | "getActorStarterPacks" => {
            let Some(actor) = params
                .get("actor")
                .filter(|s| !s.is_empty() && s.len() <= 320)
            else {
                return error("InvalidRequest", 400);
            };
            let pack = method == "getActorStarterPacks";
            let collection = if pack {
                "app.bsky.graph.starterpack"
            } else {
                "app.bsky.graph.list"
            };
            let mut rows = records(env, collection, "", actor, after, limit + 1).await?;
            let more = rows.len() > limit as usize;
            rows.truncate(limit as usize);
            let cursor = more.then(|| rows.last().map(|r| r.uri.clone())).flatten();
            let purposes: Vec<_> = pairs
                .iter()
                .filter(|(k, _)| k == "purposes")
                .map(|(_, v)| v.as_str())
                .collect();
            let items: Vec<_> = rows
                .iter()
                .map(|r| view(r, true))
                .filter(|v| {
                    purposes.is_empty()
                        || v["purpose"].as_str().is_some_and(|p| {
                            purposes
                                .iter()
                                .any(|x| p == format!("app.bsky.graph.defs#{x}"))
                        })
                })
                .collect();
            if pack {
                json!({"starterPacks":items,"cursor":cursor})
            } else {
                json!({"lists":items,"cursor":cursor})
            }
        }
        "getStarterPack" | "getStarterPacks" => {
            let uris: Vec<_> = if method == "getStarterPack" {
                params
                    .get("starterPack")
                    .into_iter()
                    .map(String::as_str)
                    .collect()
            } else {
                pairs
                    .iter()
                    .filter(|(k, _)| k == "uris")
                    .map(|(_, v)| v.as_str())
                    .collect()
            };
            if uris.is_empty() || uris.len() > 25 {
                return error("InvalidRequest", 400);
            }
            let mut items = Vec::new();
            for uri in uris {
                if let Some(r) = records(env, "app.bsky.graph.starterpack", uri, "", "", 1)
                    .await?
                    .first()
                {
                    items.push(view(r, method == "getStarterPack"));
                }
            }
            if method == "getStarterPack" {
                let Some(item) = items.into_iter().next() else {
                    return error("NotFound", 400);
                };
                json!({"starterPack":item})
            } else {
                json!({"starterPacks":items})
            }
        }
        "getList" => {
            let Some(uri) = params.get("list").filter(|v| v.len() <= 2048) else {
                return error("InvalidRequest", 400);
            };
            let Some(list) = records(env, "app.bsky.graph.list", uri, "", "", 1)
                .await?
                .into_iter()
                .next()
            else {
                return error("ListNotFound", 400);
            };
            #[derive(Deserialize)]
            struct Item {
                uri: String,
                did: String,
                handle: String,
                display_name: String,
                avatar_url: Option<String>,
            }
            let rows = env.d1("DB")?.prepare("SELECT 'at://' || a.atproto_did || '/app.bsky.graph.listitem/' || r.rkey AS uri, target.atproto_did AS did, target.handle, target.display_name, target.avatar_url FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id JOIN forum_accounts target ON target.atproto_did=json_extract(r.value_json,'$.subject') WHERE r.collection='app.bsky.graph.listitem' AND json_extract(r.value_json,'$.list')=?1 AND substr(?1, 1, length('at://' || a.atproto_did || '/app.bsky.graph.list/')) = 'at://' || a.atproto_did || '/app.bsky.graph.list/' AND a.status='active' AND target.status='active' AND ('at://' || a.atproto_did || '/app.bsky.graph.listitem/' || r.rkey) > ?2 ORDER BY uri LIMIT ?3")
                .bind_refs([&D1Type::Text(uri), &D1Type::Text(after), &D1Type::Integer(limit+1)])?.all().await?.results::<Item>()?;
            let more = rows.len() > limit as usize;
            let cursor = if more {
                rows.get(limit as usize - 1).map(|r| r.uri.clone())
            } else {
                None
            };
            let items: Vec<_> = rows.into_iter().take(limit as usize).map(|r| {
                let mut subject = json!({"did":r.did,"handle":format!("{}.social.baudeberries.com",r.handle),"displayName":r.display_name});
                if let Some(avatar)=r.avatar_url { subject["avatar"]=json!(avatar); }
                json!({"uri":r.uri,"subject":subject})
            }).collect();
            json!({"list":view(&list,true),"items":items,"cursor":cursor})
        }
        _ => return error("MethodNotFound", 404),
    };
    super::api_cors_response(Response::from_json(&result)?, origin.as_deref())
}

/// Recommend existing starter packs from the shared signed-record index.
pub(super) async fn suggested_packs(
    request: Request,
    env: &Env,
    skeleton: bool,
) -> Result<Response> {
    suggested_packs_for_account(request, env, skeleton, None).await
}

pub(super) async fn suggested_packs_for_account(
    request: Request,
    env: &Env,
    skeleton: bool,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params: BTreeMap<_, _> = request.url()?.query_pairs().into_owned().collect();
    let Some(limit) = params
        .get("limit")
        .map_or(Some(10), |v| v.parse::<i32>().ok())
        .filter(|n| (1..=25).contains(n))
    else {
        return error("InvalidRequest", 400);
    };
    let session = if let Some(token) = bearer_token(&request)? {
        let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" {
            return error("AccountTakedown", 403);
        }
        Some(actor)
    } else {
        None
    };
    if let Some(viewer) = params.get("viewer")
        && session.as_ref().is_none_or(|s| s.atproto_did != *viewer)
    {
        return error("Forbidden", 403);
    }
    let viewer =
        account_id.unwrap_or_else(|| session.as_ref().map_or("", |s| s.account_id.as_str()));
    let rows = env.d1("DB")?.prepare("SELECT 'at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey AS uri
      FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
      WHERE r.collection='app.bsky.graph.starterpack' AND a.status='active'
      AND (?1='' OR (a.id<>?1 AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE
      (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.target_account_id=?1 AND b.actor_account_id=a.id))
      AND NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?1 AND m.target_account_id=a.id)))
      ORDER BY (SELECT COUNT(*) FROM atproto_visible_repo_records i WHERE i.account_id=r.account_id AND i.collection='app.bsky.graph.listitem'
      AND json_extract(i.value_json,'$.list')=json_extract(r.value_json,'$.list')) DESC,
      (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id=a.id) DESC,uri LIMIT ?2")
      .bind_refs([&D1Type::Text(viewer),&D1Type::Integer(limit)])?.all().await?.results::<Value>()?;
    let mut packs = Vec::new();
    for row in rows {
        let uri = row["uri"].as_str().unwrap_or("");
        if skeleton {
            packs.push(json!(uri));
        } else if let Some(record) = records(env, "app.bsky.graph.starterpack", uri, "", "", 1)
            .await?
            .first()
        {
            packs.push(view(record, false));
        }
    }
    let mut response = super::api_cors_response(
        Response::from_json(&json!({"starterPacks":packs}))?,
        origin.as_deref(),
    )?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
