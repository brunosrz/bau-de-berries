//! Account recommendations ranked by the target's follows and shared audiences.
use serde_json::json;
use worker::{D1Type, Env, Method, Request, Response, Result};

pub(super) async fn follows(request: Request, env: &Env) -> Result<Response> {
    follows_for_account(request, env, None).await
}

pub(super) async fn follows_for_account(
    request: Request,
    env: &Env,
    account: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "OriginNotAllowed",
            "Origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return super::api_error(
            origin.as_deref(),
            405,
            "MethodNotAllowed",
            "Método não permitido",
        );
    }
    let actor = request
        .url()?
        .query_pairs()
        .find(|(k, _)| k == "actor")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    if actor.is_empty() || actor.len() > 320 {
        return super::api_error(origin.as_deref(), 400, "InvalidRequest", "Ator inválido");
    }
    let Some(target) = super::load_atproto_profile(env, &actor).await? else {
        return super::api_error(
            origin.as_deref(),
            404,
            "ActorNotFound",
            "Ator não encontrado",
        );
    };
    let viewer = if let Some(id) = account {
        id.to_owned()
    } else if let Some(token) = super::bearer_token(&request)? {
        let Some(session) =
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        else {
            return super::api_error(origin.as_deref(), 401, "InvalidToken", "Sessão inválida");
        };
        if session.status != "active" {
            return super::api_error(origin.as_deref(), 403, "AccountTakedown", "Conta inativa");
        }
        session.account_id
    } else {
        String::new()
    };
    // Prefer accounts followed by the target, then accounts followed by its followers.
    // All exclusions use the same effective block/mute rules as the main suggestions API.
    let rows = env.d1("DB")?.prepare("SELECT a.id,a.atproto_did,a.handle,a.display_name,a.avatar_url,a.bio,a.website_url,
      strftime('%Y-%m-%dT%H:%M:%fZ',a.created_at) AS created_at,
      (SELECT COUNT(*) FROM forum_posts p WHERE p.author_account_id=a.id AND p.status='published') AS posts_count,
      (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id=a.id) AS follows_count,
      (SELECT COUNT(*) FROM forum_follows f WHERE f.followed_account_id=a.id) AS followers_count,
      (SELECT COUNT(*) FROM forum_follows f WHERE f.follower_account_id=?1 AND f.followed_account_id=a.id) AS direct,
      (SELECT COUNT(*) FROM forum_follows f JOIN forum_follows t ON t.follower_account_id=f.follower_account_id
       WHERE f.followed_account_id=a.id AND t.followed_account_id=?1) AS shared
      FROM forum_accounts a WHERE a.status='active' AND NOT EXISTS(SELECT 1 FROM atproto_visible_repo_records visibility WHERE visibility.account_id=a.id AND visibility.collection='app.bsky.actor.contentVisibilityDeclaration' AND visibility.rkey='self' AND json_extract(visibility.value_json,'$.hideFromAlgorithmicRecommendations')=1) AND a.id<>?1 AND a.id<>?2
      AND (?2='' OR (NOT EXISTS(SELECT 1 FROM forum_follows f WHERE f.follower_account_id=?2 AND f.followed_account_id=a.id)
      AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?2 AND b.target_account_id=a.id) OR (b.actor_account_id=a.id AND b.target_account_id=?2))
      AND NOT EXISTS(SELECT 1 FROM atproto_effective_mutes m WHERE m.actor_account_id=?2 AND m.target_account_id=a.id)))
      AND NOT EXISTS(SELECT 1 FROM atproto_effective_blocks b WHERE (b.actor_account_id=?1 AND b.target_account_id=a.id) OR (b.actor_account_id=a.id AND b.target_account_id=?1))
      ORDER BY direct DESC,shared DESC,followers_count DESC,a.handle,a.id LIMIT 10")
      .bind_refs([&D1Type::Text(&target.id), &D1Type::Text(&viewer)])?
      .all().await?.results::<super::AtprotoProfileRow>()?;
    let suggestions: Vec<_> = rows.iter().map(super::atproto_profile_view).collect();
    let mut response = super::api_cors_response(
        Response::from_json(&json!({"suggestions":suggestions}))?,
        origin.as_deref(),
    )?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

/// Hydrated and skeleton recommendation contracts share the site's recommendation index.
pub(super) async fn unspecced_users(
    request: Request,
    env: &Env,
    skeleton: bool,
) -> Result<Response> {
    unspecced_users_for_account(request, env, skeleton, None).await
}

pub(super) async fn unspecced_users_for_account(
    request: Request,
    env: &Env,
    skeleton: bool,
    account_id: Option<&str>,
) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "OriginNotAllowed",
            "Origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return super::api_error(
            origin.as_deref(),
            405,
            "MethodNotAllowed",
            "Método não permitido",
        );
    }
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    let Some(limit) = params
        .get("limit")
        .map_or(Some(25), |v| v.parse::<usize>().ok())
        .filter(|n| (1..=50).contains(n))
    else {
        return super::api_error(origin.as_deref(), 400, "InvalidRequest", "Limite inválido");
    };
    if let Some(viewer) = params.get("viewer") {
        let session = if let Some(token) = super::bearer_token(&request)? {
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        } else {
            None
        };
        if session
            .as_ref()
            .is_none_or(|s| s.atproto_did != *viewer || s.status != "active")
        {
            return super::api_error(
                origin.as_deref(),
                403,
                "Forbidden",
                "Identidade do visitante inválida",
            );
        }
    }
    let mut result = super::actor_suggestions_for_account(request, env, account_id).await?;
    if result.status_code() != 200 {
        return Ok(result);
    }
    let body: serde_json::Value = result.json().await?;
    let actors: Vec<_> = body["actors"]
        .as_array()
        .into_iter()
        .flatten()
        .take(limit)
        .cloned()
        .collect();
    let value = if skeleton {
        json!({"dids":actors.iter().filter_map(|a|a["did"].as_str()).collect::<Vec<_>>()})
    } else {
        json!({"actors":actors})
    };
    let mut response = super::api_cors_response(Response::from_json(&value)?, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}

/// The recommendation service contract exposes actor DIDs and the same cursor
/// used by the hydrated actor suggestions endpoint.
pub(super) async fn suggestions_skeleton(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "OriginNotAllowed",
            "Origem não permitida",
        );
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return super::api_error(
            origin.as_deref(),
            405,
            "MethodNotAllowed",
            "Método não permitido",
        );
    }
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    if let Some(viewer) = params.get("viewer") {
        let session = if let Some(token) = super::bearer_token(&request)? {
            super::atproto_session_from_token(&token, env, "com.atproto.access").await?
        } else {
            None
        };
        if session
            .as_ref()
            .is_none_or(|s| s.atproto_did != *viewer || s.status != "active")
        {
            return super::api_error(
                origin.as_deref(),
                403,
                "Forbidden",
                "Identidade do visitante inválida",
            );
        }
    }
    // Relative recommendations are restricted to the authenticated account.
    if params
        .get("relativeToDid")
        .is_some_and(|did| params.get("viewer") != Some(did))
    {
        return super::api_error(
            origin.as_deref(),
            403,
            "Forbidden",
            "Identidade relativa inválida",
        );
    }
    let mut result = super::handle_atproto_actor_suggestions(request, env).await?;
    if result.status_code() != 200 {
        return Ok(result);
    }
    let body: serde_json::Value = result.json().await?;
    let actors: Vec<_> = body["actors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|actor| actor["did"].as_str())
        .map(|did| json!({"did":did}))
        .collect();
    let mut output = json!({"actors":actors});
    for key in ["cursor", "recIdStr"] {
        if let Some(value) = body.get(key) {
            output[key] = value.clone();
        }
    }
    if let Some(did) = params.get("relativeToDid") {
        output["relativeToDid"] = json!(did);
    }
    let mut response = super::api_cors_response(Response::from_json(&output)?, origin.as_deref())?;
    response
        .headers_mut()
        .set("Cache-Control", "private, no-store")?;
    Ok(response)
}
