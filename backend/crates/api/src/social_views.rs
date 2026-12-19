//! Public AppView projections over the shared social data and signed records.
use super::{atproto_session_from_token, bearer_token, request_origin_allowed};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use worker::{D1Type, Env, Method, Request, Response, Result};

#[derive(Deserialize)]
struct Post {
    uri: String,
    cid: String,
    value_json: String,
    did: String,
    handle: String,
    display_name: String,
    avatar: Option<String>,
    indexed_at: String,
    id: String,
    likes: i64,
    replies: i64,
    reposts: i64,
    quotes: i64,
    parent_id: Option<String>,
    #[serde(default)]
    remote: i64,
    #[serde(default)]
    remote_pds: Option<String>,
    #[serde(default)]
    remote_avatar_cid: Option<String>,
}

fn error(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error": name, "message": name}))?.with_status(status))
}

fn view(post: &Post) -> Result<Value> {
    let record: Value = serde_json::from_str(&post.value_json)
        .map_err(|e| worker::Error::RustError(e.to_string()))?;
    let handle = if post.remote != 0 {
        post.handle.clone()
    } else {
        format!("{}.social.baudeberries.com", post.handle)
    };
    let mut author = json!({"did":post.did, "handle":handle, "displayName":post.display_name});
    if let Some(avatar) = &post.avatar {
        author["avatar"] = json!(avatar);
    } else if let (Some(pds), Some(cid)) = (&post.remote_pds, &post.remote_avatar_cid)
        && let Ok(mut url) = url::Url::parse(pds)
        && cid.parse::<cid::Cid>().is_ok()
    {
        url.set_path("/xrpc/com.atproto.sync.getBlob");
        url.query_pairs_mut()
            .append_pair("did", &post.did)
            .append_pair("cid", cid);
        author["avatar"] = json!(url.as_str());
    }
    Ok(
        json!({"uri":post.uri, "cid":post.cid, "author":author, "record":record,
        "indexedAt":post.indexed_at, "likeCount":post.likes, "replyCount":post.replies,
        "repostCount":post.reposts, "quoteCount":post.quotes}),
    )
}

pub(super) async fn posts_by_uris(env: &Env, uris: &[String], viewer: &str) -> Result<Vec<Value>> {
    let encoded =
        serde_json::to_string(uris).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let rows=env.d1("DB")?.prepare("SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AS uri,r.cid,r.value_json,a.atproto_did AS did,a.handle,a.display_name,a.avatar_url AS avatar,strftime('%Y-%m-%dT%H:%M:%fZ',p.published_at) AS indexed_at,p.id,NULL AS parent_id,(SELECT COUNT(*) FROM atproto_public_engagements x WHERE x.subject_uri=wanted.value AND x.collection='app.bsky.feed.like') AS likes,(SELECT COUNT(*) FROM atproto_public_post_edges x WHERE x.subject_uri=wanted.value AND x.kind='reply') AS replies,(SELECT COUNT(*) FROM atproto_public_engagements x WHERE x.subject_uri=wanted.value AND x.collection='app.bsky.feed.repost') AS reposts,(SELECT COUNT(*) FROM atproto_public_post_edges x WHERE x.subject_uri=wanted.value AND x.kind='quote') AS quotes FROM atproto_native_posts l JOIN forum_posts p ON p.id=l.post_id JOIN forum_accounts a ON a.id=l.account_id JOIN atproto_visible_repo_records r ON r.account_id=l.account_id AND r.rkey=l.rkey AND r.collection='app.bsky.feed.post' JOIN json_each(?1) wanted ON wanted.value='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey WHERE p.status='published' AND a.status='active' AND (?2='' OR NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=a.id) OR (b.target_account_id=?2 AND b.actor_account_id=a.id))) ORDER BY CAST(wanted.key AS INTEGER)")
      .bind_refs([&D1Type::Text(&encoded),&D1Type::Text(viewer)])?.all().await?.results::<Post>()?;
    rows.iter().map(view).collect()
}

fn thread_node(
    id: &str,
    posts: &BTreeMap<String, Post>,
    depth: usize,
    visited: &mut usize,
) -> Result<Value> {
    *visited += 1;
    let post = posts
        .get(id)
        .ok_or_else(|| worker::Error::RustError("Missing thread node".into()))?;
    let mut node = json!({"$type":"app.bsky.feed.defs#threadViewPost", "post":view(post)?});
    if depth > 0 && *visited < 1000 {
        let mut replies = Vec::new();
        let mut children: Vec<_> = posts
            .values()
            .filter(|p| p.parent_id.as_deref() == Some(id))
            .collect();
        children.sort_by(|a, b| a.indexed_at.cmp(&b.indexed_at).then(a.id.cmp(&b.id)));
        for child in children {
            if *visited >= 1000 {
                break;
            }
            replies.push(thread_node(&child.id, posts, depth - 1, visited)?);
        }
        node["replies"] = json!(replies);
    }
    Ok(node)
}

pub(super) async fn thread(
    env: &Env,
    uri: &str,
    viewer: &str,
    depth: usize,
    parent_height: usize,
) -> Result<Option<Value>> {
    // A single projection keeps root and reply CIDs tied to the signed records.
    let sql = "WITH entries AS (
      SELECT p.id, p.id AS root_id, NULL AS parent_id, l.account_id, l.rkey, p.published_at AS created_at
      FROM atproto_native_posts l JOIN forum_posts p ON p.id = l.post_id WHERE p.status = 'published'
      UNION ALL
      SELECT c.id, c.post_id, COALESCE(c.parent_comment_id, c.post_id), l.account_id, l.rkey, c.created_at
      FROM atproto_native_comments l JOIN forum_comments c ON c.id = l.comment_id JOIN forum_posts p ON p.id = c.post_id
      WHERE c.status = 'published' AND p.status = 'published'
    ), resolved AS (
      SELECT e.*, 'at://' || a.atproto_did || '/app.bsky.feed.post/' || e.rkey AS uri
      FROM entries e JOIN forum_accounts a ON a.id = e.account_id WHERE a.status = 'active'
    ) SELECT e.uri, r.cid, r.value_json, a.atproto_did AS did, a.handle, a.display_name, a.avatar_url AS avatar,
      strftime('%Y-%m-%dT%H:%M:%fZ', e.created_at) AS indexed_at, e.id, e.parent_id,
      (SELECT COUNT(*) FROM atproto_public_engagements x WHERE x.subject_uri=e.uri AND x.collection='app.bsky.feed.like') AS likes,
      (SELECT COUNT(*) FROM atproto_public_post_edges x WHERE x.subject_uri=e.uri AND x.kind='reply') AS replies,
      (SELECT COUNT(*) FROM atproto_public_engagements x WHERE x.subject_uri=e.uri AND x.collection='app.bsky.feed.repost') AS reposts,
      (SELECT COUNT(*) FROM atproto_public_post_edges x WHERE x.subject_uri=e.uri AND x.kind='quote') AS quotes
      FROM resolved e JOIN forum_accounts a ON a.id = e.account_id
      JOIN atproto_visible_repo_records r ON r.account_id = e.account_id AND r.rkey = e.rkey AND r.collection = 'app.bsky.feed.post'
      WHERE e.root_id = (SELECT root_id FROM resolved WHERE uri = ?1)
      AND (?2 = '' OR NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?2 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?2)))
      ORDER BY e.created_at, e.id LIMIT 1001";
    let rows = env
        .d1("DB")?
        .prepare(sql)
        .bind_refs([&D1Type::Text(uri), &D1Type::Text(viewer)])?
        .all()
        .await?
        .results::<Post>()?;
    let Some(target) = rows.iter().find(|p| p.uri == uri).map(|p| p.id.clone()) else {
        return Ok(None);
    };
    let posts: BTreeMap<_, _> = rows.into_iter().map(|p| (p.id.clone(), p)).collect();
    let mut node = thread_node(&target, &posts, depth, &mut 0)?;
    let mut chain = Vec::new();
    let mut parent = posts.get(&target).and_then(|p| p.parent_id.clone());
    while let Some(id) = parent {
        if chain.len() >= parent_height || chain.iter().any(|p: &String| p == &id) {
            break;
        }
        let Some(post) = posts.get(&id) else {
            break;
        };
        parent = post.parent_id.clone();
        chain.push(id);
    }
    let mut parent_node = None;
    for id in chain.iter().rev() {
        let mut next =
            json!({"$type":"app.bsky.feed.defs#threadViewPost", "post":view(&posts[id])?});
        if let Some(parent) = parent_node {
            next["parent"] = parent;
        }
        parent_node = Some(next);
    }
    if let Some(parent) = parent_node {
        node["parent"] = parent;
    }
    Ok(Some(node))
}

#[derive(Deserialize)]
struct EngagementActor {
    did: String,
    handle: String,
    display_name: String,
    avatar_url: Option<String>,
    pds: Option<String>,
    avatar_cid: Option<String>,
    created_at: String,
    record_uri: String,
}

async fn engagement_views(
    env: &Env,
    method: &str,
    params: &BTreeMap<String, String>,
    viewer: &str,
    limit: u32,
    origin: Option<&str>,
) -> Result<Response> {
    let Some(uri) = params
        .get("uri")
        .filter(|uri| uri.starts_with("at://") && uri.len() <= 2048)
    else {
        return error("InvalidRequest", 400);
    };
    let cursor: (String, String) = match params.get("cursor") {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
        {
            Some(cursor) => cursor,
            None => return error("InvalidRequest", 400),
        },
        None => (String::new(), String::new()),
    };
    let kind = if method == "getLikes" {
        "like"
    } else {
        "repost"
    };
    let collection = if kind == "like" {
        "app.bsky.feed.like"
    } else {
        "app.bsky.feed.repost"
    };
    let rows = env.d1("DB")?.prepare("SELECT a.did,a.handle,a.display_name,a.avatar_url,a.pds,a.avatar_cid,
      e.created_at,'at://' || e.actor_did || '/' || e.collection || '/' || e.rkey AS record_uri
      FROM atproto_public_engagements e JOIN atproto_public_actors a ON a.did=e.actor_did
      WHERE e.collection=?1 AND e.subject_uri=?2 AND (?3='' OR e.subject_cid=?3)
      AND (?4='' OR NOT EXISTS (SELECT 1 FROM atproto_public_blocks b WHERE
        (b.actor_did=(SELECT atproto_did FROM forum_accounts WHERE id=?4) AND b.target_did=a.did)
        OR (b.actor_did=a.did AND b.target_did=(SELECT atproto_did FROM forum_accounts WHERE id=?4))))
      AND (?5='' OR e.created_at<?5 OR (e.created_at=?5 AND 'at://' || e.actor_did || '/' || e.collection || '/' || e.rkey<?6))
      ORDER BY e.created_at DESC,record_uri DESC LIMIT ?7")
        .bind_refs([&D1Type::Text(collection),&D1Type::Text(uri),
          &D1Type::Text(params.get("cid").map_or("", String::as_str)),
          &D1Type::Text(viewer),&D1Type::Text(&cursor.0),&D1Type::Text(&cursor.1),
          &D1Type::Integer(limit as i32+1)])?.all().await?.results::<EngagementActor>()?;
    let more = rows.len() > limit as usize;
    let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
    let next = if more {
        rows.last().map(|r| {
            URL_SAFE_NO_PAD
                .encode(serde_json::to_vec(&(&r.created_at, &r.record_uri)).unwrap_or_default())
        })
    } else {
        None
    };
    let entries: Vec<_> = rows
        .into_iter()
        .map(|r| {
            let mut actor = json!({"did":r.did,"handle":r.handle,"displayName":r.display_name});
            if let Some(avatar) = r.avatar_url {
                actor["avatar"] = json!(avatar);
            } else if let (Some(pds), Some(cid)) = (r.pds, r.avatar_cid)
                && let Ok(mut url) = url::Url::parse(&pds)
                && cid.parse::<cid::Cid>().is_ok()
            {
                url.set_path("/xrpc/com.atproto.sync.getBlob");
                url.query_pairs_mut()
                    .append_pair("did", &r.did)
                    .append_pair("cid", &cid);
                actor["avatar"] = json!(url.as_str());
            }
            if kind == "like" {
                json!({"actor":actor,"createdAt":r.created_at,"indexedAt":r.created_at})
            } else {
                actor
            }
        })
        .collect();
    let output = if kind == "like" {
        json!({"uri":uri, "cid":params.get("cid"), "likes":entries, "cursor":next})
    } else {
        json!({"uri":uri, "cid":params.get("cid"), "repostedBy":entries, "cursor":next})
    };
    super::api_cors_response(Response::from_json(&output)?, origin)
}

#[derive(Deserialize)]
struct LikedPost {
    uri: String,
    created_at: String,
    rkey: String,
}

async fn actor_likes(
    env: &Env,
    params: &BTreeMap<String, String>,
    viewer: Option<&str>,
    origin: Option<&str>,
) -> Result<Response> {
    let Some(viewer) = viewer else {
        return error("AuthenticationRequired", 401);
    };
    let Some(actor) = params.get("actor") else {
        return error("InvalidRequest", 400);
    };
    let limit = params
        .get("limit")
        .map_or(Some(50), |n| n.parse::<u32>().ok())
        .filter(|n| (1..=100).contains(n));
    let Some(limit) = limit else {
        return error("InvalidRequest", 400);
    };
    let cursor: (String, String) = match params.get("cursor") {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
        {
            Some(cursor) => cursor,
            None => return error("InvalidRequest", 400),
        },
        None => (String::new(), String::new()),
    };
    let db = env.d1("DB")?;
    #[derive(Deserialize)]
    struct Owner {
        id: String,
        atproto_did: String,
    }
    let owner = db.prepare("SELECT id,atproto_did FROM forum_accounts WHERE status = 'active' AND (atproto_did = ?1 OR handle = ?1 OR handle || '.social.baudeberries.com' = ?1)")
        .bind_refs([&D1Type::Text(actor)])?.first::<Owner>(None).await?;
    let Some(owner) = owner else {
        return error("ActorNotFound", 400);
    };
    if owner.id != viewer {
        return error("Forbidden", 403);
    }
    let rows = db.prepare("SELECT subject_uri AS uri,created_at,rkey FROM atproto_public_engagements WHERE actor_did=?1 AND collection='app.bsky.feed.like' AND (?2='' OR created_at<?2 OR (created_at=?2 AND rkey<?3)) ORDER BY created_at DESC,rkey DESC LIMIT ?4")
        .bind_refs([&D1Type::Text(&owner.atproto_did), &D1Type::Text(&cursor.0), &D1Type::Text(&cursor.1), &D1Type::Integer(limit as i32 + 1)])?
        .all().await?.results::<LikedPost>()?;
    let more = rows.len() > limit as usize;
    let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
    let next = if more {
        rows.last().map(|r| {
            URL_SAFE_NO_PAD
                .encode(serde_json::to_vec(&(&r.created_at, &r.rkey)).unwrap_or_default())
        })
    } else {
        None
    };
    let mut feed = Vec::new();
    for row in rows {
        if let Some(node) = thread(env, &row.uri, viewer, 0, 0).await? {
            feed.push(json!({"post":node["post"]}));
        } else if let Some(post) = super::atproto_federation::post_view(env, &row.uri).await? {
            feed.push(json!({"post":post}));
        }
    }
    super::api_cors_response(
        Response::from_json(&json!({"feed":feed,"cursor":next}))?,
        origin,
    )
}

async fn labeled_response(
    env: &Env,
    mut output: Value,
    accepted: Option<&str>,
    origin: Option<&str>,
) -> Result<Response> {
    super::moderation_labels::hydrate(env, &mut output, accepted).await?;
    let mut response = super::api_cors_response(Response::from_json(&output)?, origin)?;
    if accepted.is_none_or(|header| {
        header
            .split(',')
            .any(|part| part.trim().split(';').next() == Some("did:web:api.baudeberries.com"))
    }) {
        response
            .headers_mut()
            .set("atproto-content-labelers", "did:web:api.baudeberries.com")?;
    }
    Ok(response)
}

async fn post_versions(
    env: &Env,
    uri: &str,
    viewer: &str,
    accepted: Option<&str>,
    origin: Option<&str>,
) -> Result<Response> {
    let Ok(parsed) = crate::atproto_data::parse_at_uri(uri) else {
        return error("InvalidRequest", 400);
    };
    if parsed.collection != "app.bsky.feed.post" {
        return error("InvalidRequest", 400);
    }
    // Resolve through the same visibility checks as the current post.
    let Some(node) = thread(env, uri, viewer, 0, 0).await? else {
        return error("NotFound", 400);
    };
    #[derive(Deserialize)]
    struct Version {
        cid: String,
        bytes_base64: String,
        indexed_at: String,
        likes: i64,
        replies: i64,
        reposts: i64,
        quotes: i64,
    }
    let rows = env.d1("DB")?.prepare(
        "SELECT json_extract(o.value,'$.cid') AS cid, b.bytes_base64, strftime('%Y-%m-%dT%H:%M:%fZ',e.created_at) AS indexed_at,
         (SELECT COUNT(*) FROM atproto_visible_repo_records r WHERE r.collection='app.bsky.feed.like' AND json_extract(r.value_json,'$.subject.uri')=?3 AND json_extract(r.value_json,'$.subject.cid')=json_extract(o.value,'$.cid')) AS likes,
         (SELECT COUNT(*) FROM atproto_visible_repo_records r WHERE r.collection='app.bsky.feed.repost' AND json_extract(r.value_json,'$.subject.uri')=?3 AND json_extract(r.value_json,'$.subject.cid')=json_extract(o.value,'$.cid')) AS reposts,
         (SELECT COUNT(*) FROM atproto_visible_repo_records r WHERE r.collection='app.bsky.feed.post' AND json_extract(r.value_json,'$.reply.parent.uri')=?3 AND json_extract(r.value_json,'$.reply.parent.cid')=json_extract(o.value,'$.cid')) AS replies,
         (SELECT COUNT(*) FROM atproto_visible_repo_records r WHERE r.collection='app.bsky.feed.post' AND
           (json_extract(r.value_json,'$.embed.record.uri')=?3 AND json_extract(r.value_json,'$.embed.record.cid')=json_extract(o.value,'$.cid')
            OR json_extract(r.value_json,'$.embed.record.record.uri')=?3 AND json_extract(r.value_json,'$.embed.record.record.cid')=json_extract(o.value,'$.cid'))) AS quotes
         FROM atproto_repo_events e JOIN forum_accounts a ON a.id=e.account_id, json_each(e.operations_json) o
         JOIN atproto_repo_blocks b ON b.cid=json_extract(o.value,'$.cid')
         WHERE a.atproto_did=?1 AND json_extract(o.value,'$.path')=?2
         AND json_extract(o.value,'$.action') IN ('create','update')
         AND e.seq > COALESCE((SELECT MAX(d.seq) FROM atproto_repo_events d, json_each(d.operations_json) x
           WHERE d.account_id=e.account_id AND json_extract(x.value,'$.path')=?2 AND json_extract(x.value,'$.action')='delete'),0)
         ORDER BY e.seq DESC LIMIT 1000"
    ).bind_refs([
        &D1Type::Text(&parsed.authority),
        &D1Type::Text(&format!("{}/{}", parsed.collection, parsed.rkey)),
        &D1Type::Text(uri),
    ])?.all().await?.results::<Version>()?;
    let mut versions = Vec::new();
    let count = rows.len();
    for (index, row) in rows.into_iter().enumerate() {
        let record = base64::engine::general_purpose::STANDARD
            .decode(&row.bytes_base64)
            .ok()
            .and_then(|bytes| serde_ipld_dagcbor::from_slice(&bytes).ok())
            .and_then(|ipld| crate::atproto_data::ipld_to_json(ipld).ok());
        let Some(record) = record else {
            return error("InvalidRepositoryBlock", 500);
        };
        let mut post = node["post"].clone();
        post["cid"] = json!(row.cid);
        post["record"] = record;
        if index + 1 < count {
            post["editedAt"] = json!(row.indexed_at);
        }
        post["likeCount"] = json!(row.likes);
        post["replyCount"] = json!(row.replies);
        post["repostCount"] = json!(row.reposts);
        post["quoteCount"] = json!(row.quotes);
        versions.push(post);
    }
    if versions.is_empty() {
        return error("NotFound", 400);
    }
    labeled_response(
        env,
        json!({"uri":uri,"versions":versions}),
        accepted,
        origin,
    )
    .await
}

pub async fn handle(request: Request, env: &Env, method: &str) -> Result<Response> {
    handle_for_account(request, env, method, None).await
}

pub(super) async fn handle_for_account(
    request: Request,
    env: &Env,
    method: &str,
    account: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    let accepted = request.headers().get("atproto-accept-labelers")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let skeleton = method == "searchPostsSkeleton";
    let mut pairs: Vec<(String, String)> = request.url()?.query_pairs().into_owned().collect();
    if skeleton {
        if pairs.len() > 150
            || pairs.iter().any(|(_, v)| v.len() > 2048)
            || !pairs.iter().any(|(k, v)| k == "q" && !v.trim().is_empty())
            || pairs
                .iter()
                .any(|(k, v)| k == "sort" && v != "latest" && v != "top")
        {
            return error("BadQueryString", 400);
        }
        // Translate the public skeleton contract to the shared search filters.
        // The viewer parameter never supplies identity; only the bearer token does.
        pairs.retain(|(k, _)| k != "viewer");
        for (key, value) in &mut pairs {
            match key.as_str() {
                "author" => *key = "authors".into(),
                "lang" => *key = "languages".into(),
                "domain" => *key = "domains".into(),
                "url" => *key = "urls".into(),
                "tag" => *key = "hashtags".into(),
                "mentions" => *key = "skeletonMentions".into(),
                "sort" if value == "latest" => *value = "recent".into(),
                _ => {}
            }
        }
    }
    let method = if skeleton { "searchPostsV2" } else { method };
    let mut params: BTreeMap<_, _> = pairs.iter().cloned().collect();
    let search_v2 = method == "searchPostsV2";
    if search_v2 {
        if let Some(query) = params.get("query").cloned() {
            params.insert("q".into(), query);
        }
        if pairs.len() > 150
            || pairs.iter().any(|(_, value)| value.len() > 2048)
            || [
                "hasMedia",
                "hasVideo",
                "following",
                "repliesOnly",
                "excludeReplies",
                "allTime",
            ]
            .iter()
            .any(|key| {
                params
                    .get(*key)
                    .is_some_and(|v| v != "true" && v != "false")
            })
            || (params.get("repliesOnly").is_some_and(|v| v == "true")
                && params.get("excludeReplies").is_some_and(|v| v == "true"))
            || params
                .get("sort")
                .is_some_and(|v| v != "top" && v != "recent")
        {
            return error("InvalidRequest", 400);
        }
        if params.get("following").is_some_and(|v| v == "true")
            && account.is_none()
            && bearer_token(&request)?.is_none()
        {
            return error("AuthenticationRequired", 401);
        }
        let filters = pairs.iter().any(|(k, v)| {
            !v.is_empty()
                && matches!(
                    k.as_str(),
                    "query"
                        | "urls"
                        | "authors"
                        | "domains"
                        | "hashtags"
                        | "mentions"
                        | "languages"
                        | "excludeUrls"
                        | "excludeAuthors"
                        | "excludeDomains"
                        | "excludeHashtags"
                        | "excludeMentions"
                        | "excludeLanguages"
                        | "embeddedAtUris"
                        | "excludeEmbeddedAtUris"
                        | "threadRootUri"
                        | "replyParentUri"
                        | "since"
                        | "until"
                )
        }) || [
            "hasMedia",
            "hasVideo",
            "following",
            "repliesOnly",
            "excludeReplies",
        ]
        .iter()
        .any(|key| params.get(*key).is_some_and(|v| v == "true"));
        if (!filters && !skeleton) || params.get("q").is_some_and(|q| q.len() > 1000) {
            return error("BadQueryString", 400);
        }
    }
    let viewer = if let Some(id) = account {
        Some(id.to_owned())
    } else if let Some(token) = bearer_token(&request)? {
        let Some(session) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        Some(session.account_id)
    } else {
        None
    };
    if method == "getTimeline" && viewer.is_none() {
        return error("AuthenticationRequired", 401);
    }
    if method == "getPostVersions" {
        let Some(uri) = params.get("uri") else {
            return error("InvalidRequest", 400);
        };
        return post_versions(
            env,
            uri,
            viewer.as_deref().unwrap_or(""),
            accepted.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    if method == "getActorLikes" {
        return actor_likes(env, &params, viewer.as_deref(), origin.as_deref()).await;
    }
    if matches!(method, "getLikes" | "getRepostedBy") {
        let limit = params
            .get("limit")
            .map_or(Some(50), |n| n.parse::<u32>().ok())
            .filter(|n| (1..=100).contains(n));
        let Some(limit) = limit else {
            return error("InvalidRequest", 400);
        };
        return engagement_views(
            env,
            method,
            &params,
            viewer.as_deref().unwrap_or(""),
            limit,
            origin.as_deref(),
        )
        .await;
    }
    if method == "getPostThread" {
        let Some(uri) = params.get("uri") else {
            return error("InvalidRequest", 400);
        };
        let depth = params
            .get("depth")
            .map_or(Some(6), |n| n.parse::<usize>().ok())
            .filter(|n| *n <= 1000);
        let height = params
            .get("parentHeight")
            .map_or(Some(80), |n| n.parse::<usize>().ok())
            .filter(|n| *n <= 1000);
        let (Some(depth), Some(height)) = (depth, height) else {
            return error("InvalidRequest", 400);
        };
        let Some(node) = thread(
            env,
            uri,
            viewer.as_deref().unwrap_or(""),
            depth.min(32),
            height.min(80),
        )
        .await?
        else {
            return error("NotFound", 400);
        };
        return labeled_response(
            env,
            json!({"thread":node}),
            accepted.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    let limit = params
        .get("limit")
        .map_or(Some(50), |n| n.parse::<u32>().ok())
        .filter(|n| (1..=100).contains(n));
    let Some(limit) = limit else {
        return error("InvalidRequest", 400);
    };
    if matches!(method, "searchPosts" | "searchPostsV2" | "getTimeline") {
        return federated_search(
            env,
            &params,
            &pairs,
            viewer.as_deref().unwrap_or(""),
            limit,
            skeleton,
            method,
            accepted.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    let uris: Vec<_> = pairs
        .iter()
        .filter(|(key, _)| key == "uris")
        .map(|(_, v)| v.clone())
        .collect();
    if method == "getAuthorFeed"
        && let Some(actor) = params.get("actor")
        && let Some(feed) = super::atproto_federation::author_feed(
            env,
            actor,
            limit,
            params.get("cursor").map_or("", String::as_str),
        )
        .await?
    {
        return labeled_response(env, feed, accepted.as_deref(), origin.as_deref()).await;
    }
    if method == "getAuthorFeed" {
        if !params.contains_key("actor")
            || params.get("filter").is_some_and(|filter| {
                !matches!(
                    filter.as_str(),
                    "posts_with_replies"
                        | "posts_and_replies_only"
                        | "posts_no_replies"
                        | "posts_with_media"
                        | "posts_with_video"
                        | "posts_and_author_threads"
                )
            })
        {
            return error("InvalidRequest", 400);
        }
        return federated_search(
            env,
            &params,
            &pairs,
            viewer.as_deref().unwrap_or(""),
            limit,
            false,
            method,
            accepted.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    if method == "getPosts" && (uris.is_empty() || uris.len() > 25) {
        return error("InvalidRequest", 400);
    }
    if method == "getPosts" {
        let mut posts = Vec::new();
        for uri in &uris {
            if let Some(node) = thread(env, uri, viewer.as_deref().unwrap_or(""), 0, 0).await? {
                posts.push(node["post"].clone());
            } else if let Some(post) = super::atproto_federation::post_view(env, uri).await? {
                posts.push(post);
            }
        }
        return labeled_response(
            env,
            json!({"posts":posts}),
            accepted.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    if method == "getListFeed" {
        let Some(list) = params.get("list").filter(|s| {
            crate::atproto_data::parse_at_uri(s)
                .is_ok_and(|u| u.collection == "app.bsky.graph.list")
        }) else {
            return error("InvalidRequest", 400);
        };
        let exists: Option<i64> = env.d1("DB")?.prepare("SELECT 1 AS found FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id WHERE r.collection='app.bsky.graph.list' AND a.status='active' AND 'at://' || a.atproto_did || '/' || r.collection || '/' || r.rkey=?1")
            .bind_refs([&D1Type::Text(list)])?.first(Some("found")).await?;
        if exists.is_none() {
            return error("UnknownList", 400);
        }
    }
    if method == "getQuotes"
        && params.get("uri").is_none_or(|s| {
            !crate::atproto_data::parse_at_uri(s)
                .is_ok_and(|u| u.collection == "app.bsky.feed.post")
        })
    {
        return error("InvalidRequest", 400);
    }
    if method == "getQuotes"
        && params
            .get("sort")
            .is_some_and(|v| v != "latest" && v != "top")
    {
        return error("InvalidRequest", 400);
    }
    if method == "getQuotes" {
        return federated_search(
            env,
            &params,
            &pairs,
            viewer.as_deref().unwrap_or(""),
            limit,
            false,
            method,
            accepted.as_deref(),
            origin.as_deref(),
        )
        .await;
    }
    if method == "getAuthorFeed" && !params.contains_key("actor") {
        return error("InvalidRequest", 400);
    }
    if method == "searchPosts"
        && params
            .get("q")
            .is_none_or(|q| q.trim().is_empty() || q.len() > 1000)
    {
        return error("InvalidRequest", 400);
    }
    let cursor: Option<(String, String)> = match params.get("cursor") {
        Some(value) => match URL_SAFE_NO_PAD
            .decode(value)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
        {
            Some(cursor) => Some(cursor),
            None => return error("InvalidRequest", 400),
        },
        None => None,
    };
    let cursor_time = cursor.as_ref().map_or("", |c| c.0.as_str());
    let cursor_id = cursor.as_ref().map_or("", |c| c.1.as_str());
    let uri_json =
        serde_json::to_string(&uris).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let db = env.d1("DB")?;
    let sql = "SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AS uri, r.cid, r.value_json, a.atproto_did AS did, a.handle, a.display_name, a.avatar_url AS avatar, strftime('%Y-%m-%dT%H:%M:%fZ', p.published_at) AS indexed_at, p.id, (SELECT COUNT(*) FROM forum_reactions x WHERE x.post_id = p.id) AS likes, (SELECT COUNT(*) FROM forum_comments x WHERE x.post_id = p.id AND x.status = 'published') AS replies, (SELECT COUNT(*) FROM forum_reposts x WHERE x.post_id = p.id) AS reposts, (SELECT COUNT(*) FROM forum_posts x WHERE x.quote_post_id = p.id AND x.status = 'published') AS quotes FROM atproto_native_posts l JOIN forum_posts p ON p.id = l.post_id JOIN forum_accounts a ON a.id = l.account_id JOIN atproto_visible_repo_records r ON r.account_id = l.account_id AND r.rkey = l.rkey AND r.collection = 'app.bsky.feed.post' WHERE p.status = 'published' AND a.status = 'active' AND (?1 = '' OR NOT EXISTS (SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id = ?1 AND b.target_account_id = a.id) OR (b.actor_account_id = a.id AND b.target_account_id = ?1))) AND (?2 <> 'getPosts' OR ('at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey) IN (SELECT value FROM json_each(?3))) AND (?2 <> 'getAuthorFeed' OR a.atproto_did = ?4 OR a.handle = ?4 OR a.handle || '.social.baudeberries.com' = ?4) AND (?2 <> 'getTimeline' OR a.id = ?1 OR EXISTS (SELECT 1 FROM forum_follows f WHERE f.follower_account_id = ?1 AND f.followed_account_id = a.id)) AND (?2 <> 'getListFeed' OR EXISTS (SELECT 1 FROM atproto_visible_repo_records i WHERE i.collection='app.bsky.graph.listitem' AND json_extract(i.value_json,'$.list')=?4 AND json_extract(i.value_json,'$.subject')=a.atproto_did AND substr(?4,1,length('at://' || (SELECT atproto_did FROM forum_accounts WHERE id=i.account_id) || '/app.bsky.graph.list/'))='at://' || (SELECT atproto_did FROM forum_accounts WHERE id=i.account_id) || '/app.bsky.graph.list/')) AND (?2 <> 'getQuotes' OR p.quote_post_id IN (SELECT l2.post_id FROM atproto_native_posts l2 JOIN forum_accounts a2 ON a2.id=l2.account_id JOIN atproto_visible_repo_records r2 ON r2.account_id=l2.account_id AND r2.rkey=l2.rkey AND r2.collection='app.bsky.feed.post' WHERE 'at://' || a2.atproto_did || '/app.bsky.feed.post/' || l2.rkey=?4 AND (?9='' OR r2.cid=?9))) AND (?2 <> 'searchPosts' OR instr(lower(p.title || ' ' || p.body_markdown), lower(?5)) > 0) AND ((?10='top' AND (?6='' OR (SELECT COUNT(*) FROM forum_reactions x WHERE x.post_id=p.id)<CAST(?6 AS INTEGER) OR ((SELECT COUNT(*) FROM forum_reactions x WHERE x.post_id=p.id)=CAST(?6 AS INTEGER) AND p.id<?7))) OR (?10<>'top' AND (?6 = '' OR p.published_at < ?6 OR (p.published_at = ?6 AND p.id < ?7)))) ORDER BY CASE WHEN ?10='top' THEN (SELECT COUNT(*) FROM forum_reactions x WHERE x.post_id=p.id) ELSE 0 END DESC, CASE WHEN ?10<>'top' THEN p.published_at ELSE '' END DESC, p.id DESC LIMIT ?8";
    let mut filter_map = serde_json::Map::new();
    if search_v2 {
        for (key, value) in &pairs {
            filter_map
                .entry(key.clone())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .expect("filter array")
                .push(json!(value));
        }
    }
    if skeleton && let Some(tags) = filter_map.remove("hashtags") {
        filter_map.insert("skeletonTags".into(), tags);
    }
    let filter_json =
        serde_json::to_string(&filter_map).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let (selection, ordering) = sql
        .split_once(" ORDER BY CASE WHEN")
        .ok_or_else(|| worker::Error::RustError("Missing search ordering".into()))?;
    let skeleton_tags = if skeleton {
        " AND NOT EXISTS (SELECT 1 FROM json_each(?11,'$.skeletonTags') tag WHERE NOT EXISTS (SELECT 1 FROM json_tree(r.value_json,'$.facets') facet WHERE facet.key='tag' AND lower(facet.value)=lower(tag.value)) AND NOT EXISTS (SELECT 1 FROM json_each(r.value_json,'$.tags') t WHERE lower(t.value)=lower(tag.value))) AND (json_extract(?11,'$.skeletonMentions[0]') IS NULL OR EXISTS (SELECT 1 FROM json_tree(r.value_json,'$.facets') facet WHERE facet.key='did' AND facet.value IN (SELECT value FROM json_each(?11,'$.skeletonMentions') UNION SELECT atproto_did FROM forum_accounts WHERE handle=json_extract(?11,'$.skeletonMentions[0]') OR handle || '.social.baudeberries.com'=json_extract(?11,'$.skeletonMentions[0]'))))"
    } else {
        ""
    };
    let sql = format!(
        "{selection} {} {skeleton_tags} ORDER BY CASE WHEN{ordering}",
        include_str!("atproto_search_filters.sql")
    );
    let rows = db
        .prepare(&sql)
        .bind_refs([
            &D1Type::Text(viewer.as_deref().unwrap_or("")),
            &D1Type::Text(method),
            &D1Type::Text(&uri_json),
            &D1Type::Text(
                params
                    .get("actor")
                    .or_else(|| params.get("list"))
                    .or_else(|| params.get("uri"))
                    .map_or("", String::as_str),
            ),
            &D1Type::Text(params.get("q").map_or("", String::as_str)),
            &D1Type::Text(cursor_time),
            &D1Type::Text(cursor_id),
            &D1Type::Integer(limit as i32 + 1),
            &D1Type::Text(params.get("cid").map_or("", String::as_str)),
            &D1Type::Text(if method == "getQuotes" || search_v2 {
                params.get("sort").map_or("", String::as_str)
            } else {
                ""
            }),
            &D1Type::Text(&filter_json),
            &D1Type::Text(params.get("q").map_or("", String::as_str)),
        ])?
        .all()
        .await?
        .results::<Post>()?;
    let has_more = rows.len() > limit as usize;
    let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
    let next = if has_more {
        rows.last().map(|p| {
            // SQLite's native timestamp is used for the keyset comparison.
            let time = if (method == "getQuotes" || search_v2)
                && params.get("sort").is_some_and(|v| v == "top")
            {
                p.likes.to_string()
            } else {
                p.indexed_at
                    .replace('T', " ")
                    .trim_end_matches('Z')
                    .trim_end_matches(".000")
                    .to_owned()
            };
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&(time, &p.id)).unwrap_or_default())
        })
    } else {
        None
    };
    let posts = rows.iter().map(view).collect::<Result<Vec<_>>>()?;
    let output = if skeleton {
        json!({"posts":posts.iter().map(|post| json!({"uri":post["uri"]})).collect::<Vec<_>>(),"cursor":next})
    } else {
        match method {
            "getPosts" => json!({"posts":posts}),
            "searchPosts" | "searchPostsV2" => json!({"posts":posts,"cursor":next}),
            "getQuotes" => {
                json!({"uri":params.get("uri"),"cid":params.get("cid"),"posts":posts,"cursor":next})
            }
            _ => {
                json!({"feed":posts.into_iter().map(|post| json!({"post":post})).collect::<Vec<_>>(),"cursor":next})
            }
        }
    };
    labeled_response(env, output, accepted.as_deref(), origin.as_deref()).await
}

/// Search one projection of local and independently verified remote records.
#[allow(clippy::too_many_arguments)]
async fn federated_search(
    env: &Env,
    params: &BTreeMap<String, String>,
    pairs: &[(String, String)],
    viewer: &str,
    limit: u32,
    skeleton: bool,
    method: &str,
    accepted: Option<&str>,
    origin: Option<&str>,
) -> Result<Response> {
    let q = params.get("q").map_or("", String::as_str);
    if method == "searchPosts" && (q.trim().is_empty() || q.len() > 1000) {
        return error("InvalidRequest", 400);
    }
    let cursor: Option<(String, String)> = match params.get("cursor") {
        Some(v) => match URL_SAFE_NO_PAD
            .decode(v)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        {
            Some(c) => Some(c),
            None => return error("InvalidRequest", 400),
        },
        None => None,
    };
    let mut filters = serde_json::Map::new();
    if method == "searchPostsV2" {
        for (key, value) in pairs {
            filters
                .entry(key.clone())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(json!(value));
        }
    }
    if skeleton && let Some(tags) = filters.remove("hashtags") {
        filters.insert("skeletonTags".into(), tags);
    }
    let filters =
        serde_json::to_string(&filters).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let filter_sql = include_str!("atproto_search_filters.sql")
        .replace("p.published_at", "c.published_at")
        .replace("p.title", "c.title")
        .replace("p.body_markdown", "c.body_markdown")
        .replace("r.value_json", "c.value_json")
        .replace("a.atproto_did", "c.did")
        .replace("a.handle", "c.handle")
        .replace("a.id", "c.account_id")
        .replace("EXISTS (
       SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id = c.account_id)",
                 "EXISTS (SELECT 1 FROM atproto_public_follows f WHERE f.follower_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND f.target_did=c.did)");
    let extra = if skeleton {
        "AND NOT EXISTS (SELECT 1 FROM json_each(?11,'$.skeletonTags') tag WHERE NOT EXISTS (SELECT 1 FROM json_tree(c.value_json,'$.facets') f WHERE f.key='tag' AND lower(f.value)=lower(tag.value)) AND NOT EXISTS (SELECT 1 FROM json_each(c.value_json,'$.tags') t WHERE lower(t.value)=lower(tag.value)))
         AND (json_extract(?11,'$.skeletonMentions[0]') IS NULL OR EXISTS (SELECT 1 FROM json_tree(c.value_json,'$.facets') f WHERE f.key='did' AND (f.value IN (SELECT value FROM json_each(?11,'$.skeletonMentions')) OR f.value IN (SELECT atproto_did FROM forum_accounts WHERE handle=json_extract(?11,'$.skeletonMentions[0]') OR handle || '.social.baudeberries.com'=json_extract(?11,'$.skeletonMentions[0]')))))"
    } else {
        ""
    };
    let quote_gate = if method == "getQuotes" {
        let uri = params.get("uri").map_or("", String::as_str);
        let gate = interaction_gate(env, uri, "app.bsky.feed.postgate").await?;
        serde_json::to_string(&gate.unwrap_or(Value::Null))
            .map_err(|e| worker::Error::RustError(e.to_string()))?
    } else {
        "null".to_owned()
    };
    let timeline = method == "getTimeline";
    let author_feed = method == "getAuthorFeed";
    let (events, projection, source, cursor_filter, order) = if timeline || author_feed {
        (
            ", reposts AS (
                SELECT a.atproto_did AS actor,json_extract(r.value_json,'$.subject.uri') AS uri,
                  json_extract(r.value_json,'$.subject.cid') AS cid,
                  COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),a.created_at) AS at,
                  'at://' || a.atproto_did || '/app.bsky.feed.repost/' || r.rkey AS event_id
                FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
                WHERE r.collection='app.bsky.feed.repost' AND a.status='active'
                UNION ALL
                SELECT r.did,json_extract(r.value_json,'$.subject.uri'),json_extract(r.value_json,'$.subject.cid'),
                  COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),p.indexed_at),
                  'at://' || r.did || '/app.bsky.feed.repost/' || r.rkey
                FROM atproto_federated_records r JOIN atproto_federated_repos p ON p.did=r.did
                WHERE r.collection='app.bsky.feed.repost'
             ), timeline_events AS (
                SELECT c.uri,c.published_at AS sort_at,c.uri AS sort_id,NULL AS reason
                FROM candidates c WHERE
                  (?2='getAuthorFeed' AND (c.did=?4 OR c.handle=?4 OR c.handle || '.social.baudeberries.com'=?4))
                  OR (?2='getTimeline' AND (c.account_id=?1 OR EXISTS (
                    SELECT 1 FROM atproto_public_follows f WHERE f.follower_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND f.target_did=c.did)))
                UNION ALL
                SELECT c.uri,r.at,r.event_id,json_object('$type','app.bsky.feed.defs#reasonRepost',
                  'by',json_object('did',a.did,'handle',a.handle,'displayName',a.display_name),'indexedAt',r.at)
                FROM reposts r JOIN candidates c ON c.uri=r.uri AND c.cid=r.cid
                JOIN atproto_public_actors a ON a.did=r.actor
                WHERE (((?2='getAuthorFeed' AND (a.did=?4 OR a.handle=?4 OR a.handle || '.social.baudeberries.com'=?4))
                  OR (?2='getTimeline' AND (a.id=?1 OR EXISTS (SELECT 1 FROM atproto_public_follows f
                    WHERE f.follower_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND f.target_did=a.did)))))
                  AND NOT EXISTS (SELECT 1 FROM atproto_actor_mutes m WHERE m.account_id=?1 AND m.target_did=a.did
                    AND (m.only_reposts=1 OR (m.only_reposts=0 AND m.only_quoteposts=0)))
                  AND NOT EXISTS (SELECT 1 FROM atproto_public_blocks b WHERE
                    (b.actor_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND b.target_did=a.did)
                    OR (b.actor_did=a.did AND b.target_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1)))
             ), ranked_events AS (
                SELECT *,row_number() OVER (PARTITION BY uri ORDER BY sort_at DESC,sort_id DESC) AS position
                FROM timeline_events
             )",
            "c.*,NULL AS parent_id,e.sort_at,e.sort_id,e.reason",
            "candidates c JOIN ranked_events e ON e.uri=c.uri AND e.position=1",
            "(?6='' OR e.sort_at<?6 OR (e.sort_at=?6 AND e.sort_id<?7))",
            "e.sort_at DESC,e.sort_id DESC",
        )
    } else {
        (
            "",
            "c.*,NULL AS parent_id,c.published_at AS sort_at,c.id AS sort_id,NULL AS reason",
            "candidates c",
            "((?10='top' AND (?6='' OR c.likes<CAST(?6 AS INTEGER) OR (c.likes=CAST(?6 AS INTEGER) AND c.id<?7))) OR (?10<>'top' AND (?6='' OR c.published_at<?6 OR (c.published_at=?6 AND c.id<?7))))",
            "CASE WHEN ?10='top' THEN c.likes ELSE 0 END DESC, CASE WHEN ?10<>'top' THEN c.published_at ELSE '' END DESC,c.id DESC",
        )
    };
    let quote_filter = if method == "getQuotes" {
        "AND (COALESCE(json_extract(c.value_json,'$.embed.record.uri'),json_extract(c.value_json,'$.embed.record.record.uri'))=?4)
         AND (?9='' OR COALESCE(json_extract(c.value_json,'$.embed.record.cid'),json_extract(c.value_json,'$.embed.record.record.cid'))=?9)
         AND NOT EXISTS (SELECT 1 FROM json_each(?3,'$.detachedEmbeddingUris') detached WHERE detached.value=c.uri)"
    } else {
        ""
    };
    let mute_filter = if timeline {
        "AND NOT EXISTS (SELECT 1 FROM atproto_actor_mutes m WHERE m.account_id=?1 AND m.target_did=c.did
          AND ((m.only_reposts=0 AND m.only_quoteposts=0) OR (m.only_quoteposts=1 AND
          (json_extract(c.value_json,'$.embed.record.uri') IS NOT NULL OR json_extract(c.value_json,'$.embed.record.record.uri') IS NOT NULL))))"
    } else {
        ""
    };
    let author_filter = if author_feed {
        match params.get("filter").map(String::as_str) {
            Some("posts_no_replies") => "AND json_extract(c.value_json,'$.reply') IS NULL",
            Some("posts_and_replies_only") => {
                "AND json_extract(c.value_json,'$.reply') IS NOT NULL"
            }
            Some("posts_with_video") => {
                "AND (json_extract(c.value_json,'$.embed.video') IS NOT NULL OR json_extract(c.value_json,'$.embed.media.video') IS NOT NULL)"
            }
            Some("posts_with_media") => {
                "AND (json_extract(c.value_json,'$.embed.images') IS NOT NULL OR json_extract(c.value_json,'$.embed.video') IS NOT NULL OR json_extract(c.value_json,'$.embed.media') IS NOT NULL)"
            }
            Some("posts_and_author_threads") => {
                "AND (json_extract(c.value_json,'$.reply') IS NULL OR substr(json_extract(c.value_json,'$.reply.parent.uri'),6,length(c.did)+1)=c.did || '/')"
            }
            _ => "",
        }
    } else {
        ""
    };
    let sql = format!("WITH candidates AS (
      SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AS uri,
        r.cid,r.value_json,a.atproto_did AS did,a.handle,a.display_name,a.avatar_url AS avatar,
        strftime('%Y-%m-%dT%H:%M:%fZ',p.published_at) AS indexed_at,
        strftime('%Y-%m-%dT%H:%M:%fZ',p.published_at) AS published_at,
        p.id,a.id AS account_id,p.title,p.body_markdown,0 AS remote,NULL AS remote_pds,NULL AS remote_avatar_cid,
        (SELECT COUNT(*) FROM forum_reactions x WHERE x.post_id=p.id) +
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.like' AND json_extract(x.value_json,'$.subject.uri')='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey) AS likes,
        (SELECT COUNT(*) FROM forum_comments x WHERE x.post_id=p.id AND x.status='published') +
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.post' AND json_extract(x.value_json,'$.reply.parent.uri')='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey) AS replies,
        (SELECT COUNT(*) FROM forum_reposts x WHERE x.post_id=p.id) +
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.repost' AND json_extract(x.value_json,'$.subject.uri')='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey) AS reposts,
        (SELECT COUNT(*) FROM forum_posts x WHERE x.quote_post_id=p.id AND x.status='published') +
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.post' AND (json_extract(x.value_json,'$.embed.record.uri')='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey OR json_extract(x.value_json,'$.embed.record.record.uri')='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey)) AS quotes
      FROM atproto_native_posts l JOIN forum_posts p ON p.id=l.post_id
      JOIN forum_accounts a ON a.id=l.account_id
      JOIN atproto_visible_repo_records r ON r.account_id=l.account_id AND r.rkey=l.rkey AND r.collection='app.bsky.feed.post'
      WHERE p.status='published' AND a.status='active'
        AND (?1='' OR NOT EXISTS (SELECT 1 FROM atproto_public_blocks b WHERE
          (b.actor_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND b.target_did=a.atproto_did)
          OR (b.actor_did=a.atproto_did AND b.target_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1))))
      UNION ALL
      SELECT 'at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey,
        r.cid,r.value_json,a.atproto_did,a.handle,a.display_name,a.avatar_url,
        strftime('%Y-%m-%dT%H:%M:%fZ',c.created_at),strftime('%Y-%m-%dT%H:%M:%fZ',c.created_at),
        c.id,a.id,'',c.body_markdown,0,NULL,NULL,
        (SELECT COUNT(*) FROM atproto_public_engagements x WHERE x.subject_uri='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AND x.collection='app.bsky.feed.like'),
        (SELECT COUNT(*) FROM atproto_public_post_edges x WHERE x.subject_uri='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AND x.kind='reply'),
        (SELECT COUNT(*) FROM atproto_public_engagements x WHERE x.subject_uri='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AND x.collection='app.bsky.feed.repost'),
        (SELECT COUNT(*) FROM atproto_public_post_edges x WHERE x.subject_uri='at://' || a.atproto_did || '/app.bsky.feed.post/' || l.rkey AND x.kind='quote')
      FROM atproto_native_comments l JOIN forum_comments c ON c.id=l.comment_id
      JOIN forum_posts p ON p.id=c.post_id JOIN forum_accounts a ON a.id=l.account_id
      JOIN atproto_visible_repo_records r ON r.account_id=l.account_id AND r.rkey=l.rkey AND r.collection='app.bsky.feed.post'
      WHERE ?2 IN ('getAuthorFeed','getTimeline') AND c.status='published' AND p.status='published' AND a.status='active'
        AND (?1='' OR NOT EXISTS (SELECT 1 FROM atproto_public_blocks b WHERE
          (b.actor_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND b.target_did=a.atproto_did)
          OR (b.actor_did=a.atproto_did AND b.target_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1))))
      UNION ALL
      SELECT 'at://' || r.did || '/app.bsky.feed.post/' || r.rkey,r.cid,r.value_json,r.did,
        COALESCE(repos.verified_handle,'handle.invalid'),COALESCE(json_extract(profile.value_json,'$.displayName'),''),NULL,
        repos.indexed_at,COALESCE(strftime('%Y-%m-%dT%H:%M:%fZ',json_extract(r.value_json,'$.createdAt')),repos.indexed_at),
        'at://' || r.did || '/app.bsky.feed.post/' || r.rkey,r.did,'',COALESCE(json_extract(r.value_json,'$.text'),''),1,
        repos.pds,json_extract(profile.value_json,'$.avatar.ref.$link'),
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.like' AND json_extract(x.value_json,'$.subject.uri')='at://' || r.did || '/app.bsky.feed.post/' || r.rkey),
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.post' AND json_extract(x.value_json,'$.reply.parent.uri')='at://' || r.did || '/app.bsky.feed.post/' || r.rkey),
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.repost' AND json_extract(x.value_json,'$.subject.uri')='at://' || r.did || '/app.bsky.feed.post/' || r.rkey),
        (SELECT COUNT(*) FROM atproto_federated_records x WHERE x.collection='app.bsky.feed.post' AND (json_extract(x.value_json,'$.embed.record.uri')='at://' || r.did || '/app.bsky.feed.post/' || r.rkey OR json_extract(x.value_json,'$.embed.record.record.uri')='at://' || r.did || '/app.bsky.feed.post/' || r.rkey))
      FROM atproto_federated_records r JOIN atproto_federated_repos repos ON repos.did=r.did
      LEFT JOIN atproto_federated_records profile ON profile.did=r.did AND profile.collection='app.bsky.actor.profile' AND profile.rkey='self'
      WHERE r.collection='app.bsky.feed.post' AND NOT EXISTS (SELECT 1 FROM forum_accounts a WHERE a.atproto_did=r.did)
        AND (?1='' OR NOT EXISTS (SELECT 1 FROM atproto_public_blocks b WHERE
          (b.actor_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1) AND b.target_did=r.did)
          OR (b.actor_did=r.did AND b.target_did=(SELECT atproto_did FROM forum_accounts WHERE id=?1))))
    ) {events}
    SELECT {projection} FROM {source}
    WHERE instr(lower(c.title || ' ' || c.body_markdown),lower(?12))>0
      AND {cursor_filter}
      {author_filter} {mute_filter} {quote_filter} {filter_sql} {extra}
    ORDER BY {order} LIMIT ?8");
    let time = cursor.as_ref().map_or("", |c| c.0.as_str());
    let id = cursor.as_ref().map_or("", |c| c.1.as_str());
    let sort = if timeline || author_feed {
        ""
    } else {
        params.get("sort").map_or("", String::as_str)
    };
    let rows = env
        .d1("DB")?
        .prepare(&sql)
        .bind_refs([
            &D1Type::Text(viewer),
            &D1Type::Text(method),
            &D1Type::Text(&quote_gate),
            &D1Type::Text(
                params
                    .get("actor")
                    .or_else(|| params.get("uri"))
                    .map_or("", String::as_str),
            ),
            &D1Type::Text(q),
            &D1Type::Text(time),
            &D1Type::Text(id),
            &D1Type::Integer(limit as i32 + 1),
            &D1Type::Text(params.get("cid").map_or("", String::as_str)),
            &D1Type::Text(sort),
            &D1Type::Text(&filters),
            &D1Type::Text(q),
        ])?
        .all()
        .await?
        .results::<SearchPost>()?;
    let more = rows.len() > limit as usize;
    let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
    let next = if more {
        rows.last().map(|r| {
            let time = if sort == "top" {
                r.post.likes.to_string()
            } else {
                r.sort_at.clone()
            };
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&(time, &r.sort_id)).unwrap_or_default())
        })
    } else {
        None
    };
    let posts = rows
        .iter()
        .map(|r| view(&r.post))
        .collect::<Result<Vec<_>>>()?;
    let output = if skeleton {
        json!({"posts":posts.iter().map(|p|json!({"uri":p["uri"]})).collect::<Vec<_>>(),"cursor":next})
    } else if method == "getQuotes" {
        json!({"uri":params.get("uri"),"cid":params.get("cid"),"posts":posts,"cursor":next})
    } else if timeline || author_feed {
        let feed: Vec<_> = posts
            .into_iter()
            .zip(rows.iter())
            .map(|(post, row)| {
                let mut item = json!({"post":post});
                if let Some(reason) = row
                    .reason
                    .as_deref()
                    .and_then(|v| serde_json::from_str::<Value>(v).ok())
                {
                    item["reason"] = reason;
                }
                item
            })
            .collect();
        json!({"feed":feed,"cursor":next})
    } else {
        json!({"posts":posts,"cursor":next})
    };
    labeled_response(env, output, accepted, origin).await
}

#[derive(Deserialize)]
struct SearchPost {
    #[serde(flatten)]
    post: Post,
    sort_at: String,
    sort_id: String,
    reason: Option<String>,
}

/// Read the gate from the root author's repository. A record in another
/// repository, or pointing at another post, cannot control this thread.
async fn interaction_gate(env: &Env, root: &str, collection: &str) -> Result<Option<Value>> {
    let Ok(parsed) = crate::atproto_data::parse_at_uri(root) else {
        return Ok(None);
    };
    if parsed.collection != "app.bsky.feed.post" {
        return Ok(None);
    }
    #[derive(Deserialize)]
    struct Gate {
        value_json: String,
    }
    let gate = env.d1("DB")?.prepare(
        "SELECT r.value_json FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
         WHERE a.atproto_did=?1 AND r.collection=?3 AND r.rkey=?2
         UNION ALL SELECT value_json FROM atproto_federated_records
         WHERE did=?1 AND collection=?3 AND rkey=?2 LIMIT 1"
    ).bind_refs([&D1Type::Text(&parsed.authority), &D1Type::Text(&parsed.rkey), &D1Type::Text(collection)])?
      .first::<Gate>(None).await?;
    let value = gate.and_then(|g| serde_json::from_str::<Value>(&g.value_json).ok());
    Ok(value.filter(|v| v["post"].as_str() == Some(root)))
}

/// Resolve reply permissions for the actors present in this thread.
async fn permitted_repliers(
    env: &Env,
    root: &str,
    gate: &Value,
    node: &Value,
) -> Result<Option<std::collections::HashSet<String>>> {
    use std::collections::HashSet;
    let Some(rules) = gate.get("allow").and_then(Value::as_array) else {
        return Ok(None);
    };
    let Ok(parsed) = crate::atproto_data::parse_at_uri(root) else {
        return Ok(Some(HashSet::new()));
    };
    fn collect(node: &Value, actors: &mut HashSet<String>) {
        if let Some(did) = node["post"]["author"]["did"].as_str() {
            actors.insert(did.to_owned());
        }
        for child in node["replies"].as_array().into_iter().flatten() {
            collect(child, actors);
        }
        if let Some(parent) = node.get("parent") {
            collect(parent, actors);
        }
    }
    let mut actors = HashSet::new();
    collect(node, &mut actors);
    let mut allowed = HashSet::from([parsed.authority.clone()]);
    #[derive(Deserialize)]
    struct Row {
        did: String,
        follows: i64,
        followed: i64,
        listed: i64,
    }
    let actors =
        serde_json::to_string(&actors).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let gate_json =
        serde_json::to_string(gate).map_err(|e| worker::Error::RustError(e.to_string()))?;
    let rows = env.d1("DB")?.prepare(
      "WITH items AS (
         SELECT a.atproto_did AS owner,r.value_json AS val FROM atproto_visible_repo_records r
         JOIN forum_accounts a ON a.id=r.account_id WHERE r.collection='app.bsky.graph.listitem'
         UNION ALL SELECT did,value_json FROM atproto_federated_records WHERE collection='app.bsky.graph.listitem'
       ) SELECT candidate.value AS did,
       EXISTS(SELECT 1 FROM atproto_public_follows f WHERE f.follower_did=candidate.value AND f.target_did=?2) AS follows,
       EXISTS(SELECT 1 FROM atproto_public_follows f WHERE f.follower_did=?2 AND f.target_did=candidate.value) AS followed,
       EXISTS(SELECT 1 FROM json_each(?3,'$.allow') rule JOIN items i
          ON json_extract(i.val,'$.list')=json_extract(rule.value,'$.list')
          AND substr(json_extract(i.val,'$.list'),1,length('at://' || i.owner || '/app.bsky.graph.list/'))='at://' || i.owner || '/app.bsky.graph.list/'
          WHERE json_extract(rule.value,'$.\"$type\"')='app.bsky.feed.threadgate#listRule'
          AND json_extract(i.val,'$.subject')=candidate.value) AS listed
       FROM json_each(?1) candidate"
    ).bind_refs([&D1Type::Text(&actors), &D1Type::Text(&parsed.authority), &D1Type::Text(&gate_json)])?
      .all().await?.results::<Row>()?;
    let mention_rule = rules
        .iter()
        .any(|r| r["$type"] == "app.bsky.feed.threadgate#mentionRule");
    let follower_rule = rules
        .iter()
        .any(|r| r["$type"] == "app.bsky.feed.threadgate#followerRule");
    let following_rule = rules
        .iter()
        .any(|r| r["$type"] == "app.bsky.feed.threadgate#followingRule");
    let mentioned: HashSet<String> = if mention_rule {
        #[derive(Deserialize)]
        struct Record {
            value_json: String,
        }
        let root_record = env.d1("DB")?.prepare(
          "SELECT r.value_json FROM atproto_visible_repo_records r JOIN forum_accounts a ON a.id=r.account_id
           WHERE a.atproto_did=?1 AND r.collection='app.bsky.feed.post' AND r.rkey=?2
           UNION ALL SELECT value_json FROM atproto_federated_records WHERE did=?1 AND collection='app.bsky.feed.post' AND rkey=?2 LIMIT 1"
        ).bind_refs([&D1Type::Text(&parsed.authority), &D1Type::Text(&parsed.rkey)])?.first::<Record>(None).await?;
        let record = root_record.and_then(|r| serde_json::from_str::<Value>(&r.value_json).ok());
        record
            .as_ref()
            .and_then(|r| r["facets"].as_array())
            .into_iter()
            .flatten()
            .flat_map(|f| f["features"].as_array().into_iter().flatten())
            .filter(|f| f["$type"] == "app.bsky.richtext.facet#mention")
            .filter_map(|f| f["did"].as_str().map(str::to_owned))
            .collect()
    } else {
        HashSet::new()
    };
    for row in rows {
        if (follower_rule && row.follows != 0)
            || (following_rule && row.followed != 0)
            || row.listed != 0
            || mentioned.contains(&row.did)
        {
            allowed.insert(row.did);
        }
    }
    Ok(Some(allowed))
}

/// Flatten a thread around its anchor for the V2 client contract.
pub(super) async fn thread_v2(request: Request, env: &Env, other_only: bool) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !request_origin_allowed(origin.as_deref(), env) {
        return error("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return error("MethodNotAllowed", 405);
    }
    let params: BTreeMap<_, _> = request.url()?.query_pairs().into_owned().collect();
    let Some(anchor) = params.get("anchor").filter(|s| {
        crate::atproto_data::parse_at_uri(s).is_ok_and(|u| u.collection == "app.bsky.feed.post")
    }) else {
        return error("InvalidRequest", 400);
    };
    let Some(below) = params
        .get("below")
        .map_or(Some(6), |s| s.parse::<usize>().ok())
        .filter(|n| *n <= 20)
    else {
        return error("InvalidRequest", 400);
    };
    let Some(branch) = params
        .get("branchingFactor")
        .map_or(Some(10), |s| s.parse::<usize>().ok())
        .filter(|n| *n <= 100)
    else {
        return error("InvalidRequest", 400);
    };
    let above = match params.get("above").map(String::as_str).unwrap_or("true") {
        "true" => 80,
        "false" => 0,
        _ => return error("InvalidRequest", 400),
    };
    let sort = params.get("sort").map(String::as_str).unwrap_or("oldest");
    if !matches!(sort, "oldest" | "newest" | "top") {
        return error("InvalidRequest", 400);
    }
    let viewer = if let Some(token) = bearer_token(&request)? {
        let Some(actor) = atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return error("InvalidToken", 401);
        };
        if actor.status != "active" {
            return error("AccountTakedown", 403);
        }
        actor.account_id
    } else {
        String::new()
    };
    let Some(node) = thread(
        env,
        anchor,
        &viewer,
        if other_only { 1 } else { below },
        if other_only { 0 } else { above },
    )
    .await?
    else {
        return error("NotFound", 400);
    };
    fn item(post: &Value, depth: i32, more: usize, op: bool, hidden: bool) -> Value {
        json!({"uri":post["uri"],"depth":depth,"value":{
            "$type":"app.bsky.unspecced.defs#threadItemPost","post":post,"moreParents":false,
            "moreReplies":more,"opThread":op,"hiddenByThreadgate":hidden,"mutedByViewer":false
        }})
    }
    #[allow(clippy::too_many_arguments)]
    fn descend(
        node: &Value,
        depth: i32,
        branch: usize,
        sort: &str,
        out: &mut Vec<Value>,
        other: &mut bool,
        root_did: &str,
        parent_op: bool,
        hidden: &std::collections::HashSet<String>,
        other_only: bool,
        allowed: Option<&std::collections::HashSet<String>>,
    ) {
        let mut replies: Vec<_> = node["replies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["post"].is_object())
            .filter(|n| {
                allowed.is_none_or(|set| {
                    n["post"]["author"]["did"]
                        .as_str()
                        .is_some_and(|did| set.contains(did))
                })
            })
            .filter(|n| {
                n["post"]["uri"]
                    .as_str()
                    .is_some_and(|uri| hidden.contains(uri) == other_only)
            })
            .collect();
        replies.sort_by(|a, b| {
            let order = match sort {
                "newest" => b["post"]["indexedAt"]
                    .as_str()
                    .cmp(&a["post"]["indexedAt"].as_str()),
                "top" => b["post"]["likeCount"]
                    .as_i64()
                    .cmp(&a["post"]["likeCount"].as_i64()),
                _ => a["post"]["indexedAt"]
                    .as_str()
                    .cmp(&b["post"]["indexedAt"].as_str()),
            };
            order.then_with(|| a["post"]["uri"].as_str().cmp(&b["post"]["uri"].as_str()))
        });
        let limit = if depth == 0 { usize::MAX } else { branch };
        let count = node["post"]["replyCount"].as_u64().unwrap_or(0) as usize;
        let omitted = count.saturating_sub(replies.len().min(limit));
        if omitted > 0 {
            *other = true;
        }
        let op = parent_op && node["post"]["author"]["did"].as_str() == Some(root_did);
        out.push(item(
            &node["post"],
            depth,
            omitted,
            op,
            node["post"]["uri"]
                .as_str()
                .is_some_and(|uri| hidden.contains(uri)),
        ));
        for reply in replies.into_iter().take(limit) {
            descend(
                reply,
                depth + 1,
                branch,
                sort,
                out,
                other,
                root_did,
                op,
                hidden,
                other_only,
                allowed,
            );
        }
    }
    let gate_root = node["post"]["record"]["reply"]["root"]["uri"]
        .as_str()
        .unwrap_or(anchor);
    let gate = interaction_gate(env, gate_root, "app.bsky.feed.threadgate").await?;
    let hidden: std::collections::HashSet<String> = gate
        .as_ref()
        .and_then(|g| g["hiddenReplies"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let allowed = if let Some(gate) = &gate {
        permitted_repliers(env, gate_root, gate, &node).await?
    } else {
        None
    };
    let mut parents = Vec::new();
    let mut parent = &node["parent"];
    while parent["post"].is_object() && parents.len() < 80 {
        parents.push(&parent["post"]);
        parent = &parent["parent"];
    }
    let root_uri = node["post"]["record"]["reply"]["root"]["uri"]
        .as_str()
        .unwrap_or(anchor);
    let root_did = root_uri.split('/').nth(2).unwrap_or("");
    let mut items = Vec::new();
    let mut op = true;
    for (index, post) in parents.iter().rev().enumerate() {
        op = op && post["author"]["did"].as_str() == Some(root_did);
        items.push(item(
            post,
            index as i32 - parents.len() as i32,
            0,
            op,
            post["uri"].as_str().is_some_and(|uri| hidden.contains(uri)),
        ));
    }
    let mut other = false;
    if other_only {
        if let Some(replies) = node["replies"].as_array() {
            for reply in replies {
                let post = &reply["post"];
                if post["uri"].as_str().is_some_and(|uri| hidden.contains(uri))
                    && allowed.as_ref().is_none_or(|set| {
                        post["author"]["did"]
                            .as_str()
                            .is_some_and(|did| set.contains(did))
                    })
                {
                    items.push(item(
                        post,
                        1,
                        0,
                        post["author"]["did"].as_str() == Some(root_did),
                        true,
                    ));
                }
            }
        }
    } else {
        descend(
            &node,
            0,
            branch,
            sort,
            &mut items,
            &mut other,
            root_did,
            op,
            &hidden,
            false,
            allowed.as_ref(),
        );
    }
    let output = if other_only {
        json!({"thread":items})
    } else {
        json!({"thread":items,"hasOtherReplies":other})
    };
    let mut response = super::api_cors_response(Response::from_json(&output)?, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
