//! Administrative invite management and atomic redemption for PDS signups.
use serde_json::{Value, json};
use worker::{D1Type, Env, Method, Request, Response, Result};

fn fail(name: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({"error":name,"message":name}))?.with_status(status))
}

pub(super) async fn available(env: &Env, code: &str, did: Option<&str>) -> Result<bool> {
    let row = env.d1("DB")?.prepare("SELECT 1 AS ok FROM atproto_invite_codes c WHERE c.code=?1 AND (EXISTS(SELECT 1 FROM atproto_invite_uses u WHERE u.code=c.code AND u.used_by=?2) OR (c.disabled=0 AND (SELECT COUNT(*) FROM atproto_invite_uses u WHERE u.code=c.code)<c.use_count AND NOT EXISTS(SELECT 1 FROM atproto_invite_uses u WHERE u.used_by=?2)))")
      .bind_refs([&D1Type::Text(code), &D1Type::Text(did.unwrap_or(""))])?.first::<Value>(None).await?;
    Ok(row.is_some())
}

pub(super) async fn redeem(env: &Env, code: &str, did: &str) -> Result<bool> {
    let db = env.d1("DB")?;
    if !available(env, code, Some(did)).await? {
        return Ok(false);
    }
    // Existing redemption is idempotent. The trigger checks capacity at insertion.
    let result = db.prepare("INSERT INTO atproto_invite_uses(code,used_by) SELECT ?1,?2 WHERE NOT EXISTS(SELECT 1 FROM atproto_invite_uses WHERE used_by=?2)")
      .bind_refs([&D1Type::Text(code), &D1Type::Text(did)])?.run().await;
    Ok(result.is_ok())
}

/// List only invitations assigned to the authenticated account.
pub(super) async fn account_codes(request: Request, env: &Env) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return fail("OriginNotAllowed", 403);
    }
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, OPTIONS");
    }
    if request.method() != Method::Get {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return fail("InvalidToken", 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return fail("Forbidden", 403);
    }
    let params: std::collections::BTreeMap<_, _> =
        request.url()?.query_pairs().into_owned().collect();
    let boolean = |key: &str| match params.get(key).map(String::as_str) {
        None | Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    };
    let (Some(include_used), Some(_create_available)) =
        (boolean("includeUsed"), boolean("createAvailable"))
    else {
        return fail("InvalidRequest", 400);
    };
    // This installation issues invitations administratively; it has no earned-invite policy.
    let rows = env.d1("DB")?.prepare(
        "SELECT c.*, (SELECT COUNT(*) FROM atproto_invite_uses u WHERE u.code=c.code) AS used, \
         (SELECT json_group_array(json_object('usedBy',used_by,'usedAt',strftime('%Y-%m-%dT%H:%M:%fZ',used_at))) FROM atproto_invite_uses u WHERE u.code=c.code) AS uses \
         FROM atproto_invite_codes c WHERE c.for_account=?1 AND c.disabled=0 \
         AND (?2=1 OR (SELECT COUNT(*) FROM atproto_invite_uses u WHERE u.code=c.code)<c.use_count) \
         ORDER BY c.created_at DESC,c.code DESC"
    ).bind_refs([&D1Type::Text(&actor.atproto_did), &D1Type::Integer(i32::from(include_used))])?
        .all().await?.results::<Value>()?;
    let codes: Vec<_> = rows
        .into_iter()
        .map(|r| {
            let uses: Value =
                serde_json::from_str(r["uses"].as_str().unwrap_or("[]")).unwrap_or(json!([]));
            json!({"code":r["code"],"forAccount":r["for_account"],"createdBy":r["created_by"],
          "createdAt":r["created_at"].as_str().unwrap_or("").replace(' ',"T") + "Z",
          "disabled":false,"available":r["use_count"],"uses":uses})
        })
        .collect();
    super::api_cors_response(
        Response::from_json(&json!({"codes":codes}))?,
        origin.as_deref(),
    )
}

pub(super) async fn handle(mut request: Request, env: &Env, method: &str) -> Result<Response> {
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return fail("OriginNotAllowed", 403);
    }
    let read = method == "getInviteCodes";
    if request.method() == Method::Options {
        return super::api_preflight(origin.as_deref(), "GET, POST, OPTIONS");
    }
    if (read && request.method() != Method::Get) || (!read && request.method() != Method::Post) {
        return fail("MethodNotAllowed", 405);
    }
    if !super::is_local(env) && !super::rate_limit_allowed(&request, env).await {
        return fail("RateLimitExceeded", 429);
    }
    let Some(token) = super::bearer_token(&request)? else {
        return fail("AuthenticationRequired", 401);
    };
    let Some(actor) = super::atproto_session_from_token(&token, env, "com.atproto.access").await?
    else {
        return fail("InvalidToken", 401);
    };
    if actor.status != "active" || actor.privileged != 1 || actor.app_password_id.is_some() {
        return fail("Forbidden", 403);
    }
    let db = env.d1("DB")?;
    let (roles, permissions) = super::account_roles_and_permissions(&db, &actor.account_id).await?;
    let subject = crate::authorization::SubjectAttributes {
        account_id: actor.account_id.clone(),
        active: true,
        roles: roles.into_iter().collect(),
        permissions,
    };
    if !crate::authorization::authorize(
        &subject,
        crate::authorization::Action::ManageAccountCredentials,
        None,
        None,
    )
    .allowed
    {
        return fail("Forbidden", 403);
    }
    if read {
        let params: std::collections::BTreeMap<_, _> =
            request.url()?.query_pairs().into_owned().collect();
        let Some(limit) = params
            .get("limit")
            .map_or(Some(100), |v| v.parse::<i32>().ok())
            .filter(|n| (1..=500).contains(n))
        else {
            return fail("InvalidRequest", 400);
        };
        let offset = match params.get("cursor") {
            Some(v) => match v.parse::<i32>() {
                Ok(n) if (0..=1_000_000).contains(&n) => n,
                _ => return fail("InvalidRequest", 400),
            },
            None => 0,
        };
        let sort = params.get("sort").map_or("recent", String::as_str);
        if !matches!(sort, "recent" | "usage") {
            return fail("InvalidRequest", 400);
        }
        let rows = db.prepare("SELECT c.*, (SELECT COUNT(*) FROM atproto_invite_uses u WHERE u.code=c.code) AS used, (SELECT json_group_array(json_object('usedBy',used_by,'usedAt',strftime('%Y-%m-%dT%H:%M:%fZ',used_at))) FROM atproto_invite_uses u WHERE u.code=c.code) AS uses FROM atproto_invite_codes c ORDER BY CASE WHEN ?1='usage' THEN (SELECT COUNT(*) FROM atproto_invite_uses u WHERE u.code=c.code) ELSE 0 END DESC,c.created_at DESC,c.code DESC LIMIT ?2 OFFSET ?3")
          .bind_refs([&D1Type::Text(sort),&D1Type::Integer(limit+1),&D1Type::Integer(offset)])?.all().await?.results::<Value>()?;
        let more = rows.len() > limit as usize;
        let codes: Vec<_> = rows.into_iter().take(limit as usize).map(|r| {
            let uses: Value = serde_json::from_str(r["uses"].as_str().unwrap_or("[]")).unwrap_or(json!([]));
            json!({"code":r["code"],"forAccount":r["for_account"],"createdBy":r["created_by"],
              "createdAt":r["created_at"].as_str().unwrap_or("").replace(' ',"T") + "Z",
              "disabled":r["disabled"] == 1,"available":if r["disabled"] == 1 { 0 } else { r["use_count"].as_i64().unwrap_or(0)-r["used"].as_i64().unwrap_or(0) },"uses":uses})
        }).collect();
        let mut output = json!({"codes":codes});
        if more {
            output["cursor"] = json!((offset + limit).to_string());
        }
        return super::api_cors_response(Response::from_json(&output)?, origin.as_deref());
    }
    let bytes = request.bytes().await?;
    if bytes.len() > 32768 {
        return fail("InvalidRequest", 400);
    }
    let input: Value = if bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => return fail("InvalidRequest", 400),
        }
    };
    if method == "disableInviteCodes"
        || method == "disableAccountInvites"
        || method == "enableAccountInvites"
    {
        let strings = |key: &str| -> Option<Vec<String>> {
            match input.get(key) {
                None => Some(vec![]),
                Some(v) => v.as_array().filter(|a| a.len() <= 500).and_then(|a| {
                    a.iter()
                        .map(|v| v.as_str().filter(|s| s.len() <= 2048).map(str::to_owned))
                        .collect()
                }),
            }
        };
        let Some(codes) = strings("codes") else {
            return fail("InvalidRequest", 400);
        };
        let Some(mut accounts) = strings("accounts") else {
            return fail("InvalidRequest", 400);
        };
        if method != "disableInviteCodes" {
            let Some(account) = input["account"]
                .as_str()
                .filter(|s| s.starts_with("did:") && s.len() <= 2048)
            else {
                return fail("InvalidRequest", 400);
            };
            accounts.push(account.to_owned());
        }
        let codes = json!(codes).to_string();
        let accounts = json!(accounts).to_string();
        let disabled = if method == "enableAccountInvites" {
            0
        } else {
            1
        };
        let mut statements = vec![
          db.prepare("UPDATE atproto_invite_codes SET disabled=1 WHERE code IN (SELECT value FROM json_each(?1))")
            .bind_refs([&D1Type::Text(&codes)])?
        ];
        if method == "disableInviteCodes" {
            statements.push(db.prepare("UPDATE atproto_invite_codes SET disabled=1 WHERE for_account IN (SELECT value FROM json_each(?1))")
              .bind_refs([&D1Type::Text(&accounts)])?);
        } else {
            statements.push(db.prepare("UPDATE forum_accounts SET atproto_invites_disabled=?1 WHERE atproto_did IN (SELECT value FROM json_each(?2))")
              .bind_refs([&D1Type::Integer(disabled),&D1Type::Text(&accounts)])?);
        }
        db.batch(statements).await?;
        return super::api_cors_response(Response::from_json(&json!({}))?, origin.as_deref());
    }
    let Some(use_count) = input["useCount"]
        .as_i64()
        .filter(|v| (1..=1000).contains(v))
    else {
        return fail("InvalidRequest", 400);
    };
    let count = if method == "createInviteCode" {
        1
    } else {
        match input
            .get("codeCount")
            .map_or(Some(1), Value::as_i64)
            .filter(|n| (1..=20).contains(n))
        {
            Some(n) => n,
            None => return fail("InvalidRequest", 400),
        }
    };
    let accounts: Vec<String> = if method == "createInviteCode" {
        match input.get("forAccount") {
            None => vec!["admin".into()],
            Some(v) => match v.as_str() {
                Some(s) => vec![s.to_owned()],
                None => return fail("InvalidRequest", 400),
            },
        }
    } else {
        match input.get("forAccounts") {
            None => vec!["admin".into()],
            Some(v) => match v
                .as_array()
                .filter(|v| !v.is_empty() && v.len() <= 20)
                .and_then(|v| {
                    v.iter()
                        .map(|a| a.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                }) {
                Some(a) => a,
                None => return fail("InvalidRequest", 400),
            },
        }
    };
    let mut output = Vec::new();
    let mut statements = Vec::new();
    for account in accounts {
        if account != "admin" {
            let found = db.prepare("SELECT 1 AS ok FROM forum_accounts WHERE atproto_did=?1 AND status='active' AND atproto_invites_disabled=0")
              .bind_refs([&D1Type::Text(&account)])?.first::<Value>(None).await?;
            if found.is_none() {
                return fail("AccountNotFound", 400);
            }
        }
        let mut codes = Vec::new();
        for _ in 0..count {
            let code = format!("bdb-{}", super::new_token());
            statements.push(db.prepare("INSERT INTO atproto_invite_codes(code,for_account,created_by,use_count) VALUES (?1,?2,?3,?4)")
              .bind_refs([&D1Type::Text(&code),&D1Type::Text(&account),&D1Type::Text(&actor.atproto_did),&D1Type::Integer(use_count as i32)])?);
            codes.push(code);
        }
        output.push(json!({"account":account,"codes":codes}));
    }
    db.batch(statements).await?;
    let result = if method == "createInviteCode" {
        json!({"code":output[0]["codes"][0]})
    } else {
        json!({"codes":output})
    };
    super::api_cors_response(Response::from_json(&result)?, origin.as_deref())
}
