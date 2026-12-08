use crate::origin_is_allowed;
use async_graphql::Request as GraphqlRequest;
use serde::{Deserialize, Serialize};
use worker::{Context, Env, Method, Request, Response, Result};

const GRAPHQL_PATH: &str = "/graphql";
const FORUM_POSTS_PATH: &str = "/forum/posts";
const LOCAL_BINDINGS_PATH: &str = "/__local/bindings";
const LOCAL_OPERATIONS_PATH: &str = "/__local/operations";
const MAX_GRAPHQL_BODY_BYTES: usize = 64 * 1024;

#[derive(Serialize)]
struct LocalOperationsProbe {
    passed: bool,
}

#[derive(Serialize)]
struct PublicError {
    error: &'static str,
}

#[derive(Deserialize)]
struct ForumQuery {
    first: Option<i32>,
    after: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase", deserialize = "snake_case"))]
struct ForumPostRecord {
    id: String,
    title: String,
    body_markdown: String,
    author_display_name: String,
    author_avatar_url: Option<String>,
    project_url: Option<String>,
    published_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForumPostsPage {
    nodes: Vec<ForumPostRecord>,
    page_info: ForumPageInfo,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForumPageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Serialize)]
struct ForumPageError {
    error: &'static str,
    code: &'static str,
}

#[worker::event(fetch)]
pub async fn main(mut request: Request, env: Env, _context: Context) -> Result<Response> {
    let request_path = request.url()?.path().to_owned();
    let preview_prefix = env
        .var("PREVIEW_PATH_PREFIX")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let Some(path) = crate::strip_preview_path_prefix(&request_path, &preview_prefix) else {
        return Response::error("not found", 404);
    };
    if path == LOCAL_OPERATIONS_PATH {
        if !is_local(&env) {
            return Response::error("not found", 404);
        }
        if request.method() != Method::Get {
            return Response::error("method not allowed", 405);
        }
        return match crate::d1_operations::verify_local_storage(&env).await {
            Ok(()) => Response::from_json(&LocalOperationsProbe { passed: true }),
            Err(_) => Response::from_json(&PublicError {
                error: "verificação local de D1 falhou",
            })
            .map(|response| response.with_status(500)),
        };
    }
    if path == LOCAL_BINDINGS_PATH {
        if !is_local(&env) {
            return Response::error("not found", 404);
        }
        if request.method() != Method::Get {
            return Response::error("method not allowed", 405);
        }
        return match crate::verify_local_bindings(&env).await {
            Ok(probe) => Response::from_json(&probe),
            Err(error) => Response::from_json(&PublicError { error })
                .map(|response| response.with_status(500)),
        };
    }
    if path == FORUM_POSTS_PATH {
        let allowed_origins = env
            .var("ALLOWED_ORIGINS")
            .map(|value| value.to_string())
            .unwrap_or_default();
        let origin = request.headers().get("Origin")?;
        if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
            return response_with_cors(
                Response::error("origin not allowed", 403)?,
                origin.as_deref(),
            );
        }
        if request.method() == Method::Options {
            let mut response = Response::empty()?.with_status(204);
            set_cors_headers(&mut response, origin.as_deref())?;
            response
                .headers_mut()
                .set("Access-Control-Allow-Methods", "GET, OPTIONS")?;
            response
                .headers_mut()
                .set("Access-Control-Allow-Headers", "Content-Type")?;
            response
                .headers_mut()
                .set("Access-Control-Max-Age", "600")?;
            return Ok(response);
        }
        if request.method() != Method::Get {
            return response_with_cors(
                Response::error("method not allowed", 405)?,
                origin.as_deref(),
            );
        }
        if !is_local(&env) && !rate_limit_allowed(&request, &env).await {
            return response_with_cors(
                Response::from_json(&PublicError {
                    error: "limite de requisições excedido",
                })?
                .with_status(429),
                origin.as_deref(),
            );
        }
        let query = match request.query::<ForumQuery>() {
            Ok(query) => query,
            Err(_) => {
                return response_with_cors(
                    Response::from_json(&ForumPageError {
                        error: "parâmetros inválidos",
                        code: "INVALID_PAGINATION",
                    })?
                    .with_status(400),
                    origin.as_deref(),
                );
            }
        };
        let mut response = match load_forum_posts(&env, query).await {
            Ok(page) => Response::from_json(&page)?,
            Err(ForumLoadError::InvalidPagination) => Response::from_json(&ForumPageError {
                error: "parâmetros de paginação inválidos",
                code: "INVALID_PAGINATION",
            })?
            .with_status(400),
            Err(ForumLoadError::Storage) => Response::from_json(&PublicError {
                error: "não foi possível carregar as publicações",
            })?
            .with_status(500),
        };
        set_cors_headers(&mut response, origin.as_deref())?;
        response
            .headers_mut()
            .set("Cache-Control", "public, max-age=30, s-maxage=60")?;
        response
            .headers_mut()
            .set("X-Content-Type-Options", "nosniff")?;
        return Ok(response);
    }
    if path != GRAPHQL_PATH {
        return Response::error("not found", 404);
    }

    let allowed_origins = env
        .var("ALLOWED_ORIGINS")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let origin = request.headers().get("Origin")?;
    if !origin_is_allowed(origin.as_deref(), &allowed_origins) {
        return response_with_cors(
            Response::error("origin not allowed", 403)?,
            origin.as_deref(),
        );
    }

    if request.method() == Method::Options {
        let mut response = Response::empty()?.with_status(204);
        set_cors_headers(&mut response, origin.as_deref())?;
        response
            .headers_mut()
            .set("Access-Control-Allow-Methods", "POST, OPTIONS")?;
        response
            .headers_mut()
            .set("Access-Control-Allow-Headers", "Content-Type")?;
        response
            .headers_mut()
            .set("Access-Control-Max-Age", "600")?;
        return Ok(response);
    }

    if request.method() != Method::Post {
        return response_with_cors(
            Response::error("method not allowed", 405)?,
            origin.as_deref(),
        );
    }

    let content_type = request.headers().get("Content-Type")?;
    if !content_type
        .as_deref()
        .is_some_and(|value| value.to_ascii_lowercase().starts_with("application/json"))
    {
        return response_with_cors(
            Response::error("unsupported media type", 415)?,
            origin.as_deref(),
        );
    }

    if let Some(content_length) = request.headers().get("Content-Length")? {
        match content_length.parse::<usize>() {
            Ok(length) if length > MAX_GRAPHQL_BODY_BYTES => {
                return response_with_cors(
                    Response::error("request body too large", 413)?,
                    origin.as_deref(),
                );
            }
            Err(_) => {
                return response_with_cors(
                    Response::error("invalid content length", 400)?,
                    origin.as_deref(),
                );
            }
            _ => {}
        }
    }

    let body = request.bytes().await?;
    if body.len() > MAX_GRAPHQL_BODY_BYTES {
        return response_with_cors(
            Response::error("request body too large", 413)?,
            origin.as_deref(),
        );
    }

    if !is_local(&env) && !rate_limit_allowed(&request, &env).await {
        return response_with_cors(
            Response::from_json(&PublicError {
                error: "limite de requisições excedido",
            })?
            .with_status(429),
            origin.as_deref(),
        );
    }

    let graphql_request = match serde_json::from_slice::<GraphqlRequest>(&body) {
        Ok(request) => request.data(env),
        Err(_) => {
            return response_with_cors(
                Response::from_json(&PublicError {
                    error: "corpo GraphQL inválido",
                })?
                .with_status(400),
                origin.as_deref(),
            );
        }
    };

    let graphql_response = crate::build_schema().execute(graphql_request).await;
    let mut response = Response::from_json(&graphql_response)?;
    set_cors_headers(&mut response, origin.as_deref())?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    response
        .headers_mut()
        .set("X-Content-Type-Options", "nosniff")?;
    Ok(response)
}

enum ForumLoadError {
    InvalidPagination,
    Storage,
}

async fn load_forum_posts(
    env: &Env,
    query: ForumQuery,
) -> std::result::Result<ForumPostsPage, ForumLoadError> {
    use crate::forum_pagination::{ForumCursor, decode_cursor, encode_cursor, validate_page_size};
    use worker::D1Type;

    let first = validate_page_size(query.first).map_err(|_| ForumLoadError::InvalidPagination)?;
    let cursor = match query.after.as_deref() {
        Some(value) => Some(decode_cursor(value).ok_or(ForumLoadError::InvalidPagination)?),
        None => None,
    };
    let database = env.d1("DB").map_err(|_| ForumLoadError::Storage)?;
    let limit = D1Type::Integer((first + 1) as i32);
    let status = D1Type::Text("published");
    let result = if let Some(cursor) = cursor.as_ref() {
        let published_at = D1Type::Text(&cursor.published_at);
        let post_id = D1Type::Text(&cursor.post_id);
        database
            .prepare("SELECT id, title, body_markdown, author_display_name, author_avatar_url, project_url, published_at FROM forum_posts WHERE status = ?1 AND (published_at < ?2 OR (published_at = ?2 AND id < ?3)) ORDER BY published_at DESC, id DESC LIMIT ?4")
            .bind_refs([&status, &published_at, &post_id, &limit])
            .map_err(|_| ForumLoadError::Storage)?
            .all()
            .await
            .map_err(|_| ForumLoadError::Storage)?
    } else {
        database
            .prepare("SELECT id, title, body_markdown, author_display_name, author_avatar_url, project_url, published_at FROM forum_posts WHERE status = ?1 ORDER BY published_at DESC, id DESC LIMIT ?2")
            .bind_refs([&status, &limit])
            .map_err(|_| ForumLoadError::Storage)?
            .all()
            .await
            .map_err(|_| ForumLoadError::Storage)?
    };
    let mut nodes = result
        .results::<ForumPostRecord>()
        .map_err(|_| ForumLoadError::Storage)?;
    let has_next_page = nodes.len() > first;
    nodes.truncate(first);
    let end_cursor = nodes.last().map(|post| {
        encode_cursor(&ForumCursor {
            published_at: post.published_at.clone(),
            post_id: post.id.clone(),
        })
    });
    Ok(ForumPostsPage {
        nodes,
        page_info: ForumPageInfo {
            has_next_page,
            end_cursor,
        },
    })
}
fn is_local(env: &Env) -> bool {
    env.var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "local")
}

async fn rate_limit_allowed(request: &Request, env: &Env) -> bool {
    let Ok(Some(client_ip)) = request.headers().get("CF-Connecting-IP") else {
        return false;
    };
    let Ok(limiter) = env.rate_limiter("GRAPHQL_RATE_LIMITER") else {
        return false;
    };
    limiter
        .limit(client_ip)
        .await
        .is_ok_and(|outcome| outcome.success)
}

fn response_with_cors(mut response: Response, origin: Option<&str>) -> Result<Response> {
    set_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

fn set_cors_headers(response: &mut Response, origin: Option<&str>) -> Result<()> {
    if let Some(origin) = origin {
        response
            .headers_mut()
            .set("Access-Control-Allow-Origin", origin)?;
        response.headers_mut().set("Vary", "Origin")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::MAX_GRAPHQL_BODY_BYTES;
    use crate::origin_is_allowed;

    #[test]
    fn cors_accepts_only_exact_configured_origins() {
        let allowlist = "https://www.baudeberries.com, http://localhost:5173";
        assert!(origin_is_allowed(
            Some("https://www.baudeberries.com"),
            allowlist
        ));
        assert!(origin_is_allowed(Some("http://localhost:5173"), allowlist));
        assert!(!origin_is_allowed(Some("https://evil.example"), allowlist));
        assert!(!origin_is_allowed(
            Some("https://www.baudeberries.com.evil.example"),
            allowlist
        ));
        assert!(origin_is_allowed(None, allowlist));
    }

    #[test]
    fn graphql_body_limit_is_finite_and_documented_in_bytes() {
        assert_eq!(MAX_GRAPHQL_BODY_BYTES, 65_536);
    }
}
