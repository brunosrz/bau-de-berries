//! Rotas REST da loja. A identidade e as permissões vêm da sessão compartilhada
//! da plataforma; catálogo e conteúdo comercial ficam no D1 do worker.

use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{D1Database, D1Type, Env, Method, Request, Response, Result};

use crate::authorization::SiteRole;

const MAX_GAME_INPUT_BYTES: usize = 32 * 1024;

#[derive(Deserialize)]
struct GamesQuery {
    q: Option<String>,
    genre: Option<String>,
    page: Option<i32>,
    size: Option<i32>,
    sort: Option<String>,
}

#[derive(Deserialize)]
struct CheckoutInput {
    #[serde(rename = "gameIds")]
    game_ids: Vec<i32>,
    #[serde(rename = "paymentMethod")]
    payment_method: String,
    #[serde(rename = "redeemPoints")]
    redeem_points: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum GenreInput {
    Text(String),
    List(Vec<String>),
}

impl GenreInput {
    fn normalize(self) -> String {
        let entries = match self {
            Self::Text(value) => value.split(',').map(str::to_owned).collect(),
            Self::List(values) => values,
        };
        let mut normalized = Vec::<String>::new();
        for entry in entries {
            let entry = entry.trim();
            if !entry.is_empty()
                && !normalized
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(entry))
            {
                normalized.push(entry.to_owned());
            }
        }
        normalized.join(", ")
    }
}

#[derive(Deserialize)]
struct GameRow {
    id: i32,
    title: String,
    genre: String,
    price_minor: i32,
    rating_centi: i32,
    description: String,
    image_url: String,
    hero_image: String,
}

#[derive(Deserialize)]
struct CountRow {
    total: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameResponse {
    id: i32,
    title: String,
    genre: String,
    price: f64,
    rating: f64,
    description: String,
    image_url: String,
    hero_image: String,
}

impl From<GameRow> for GameResponse {
    fn from(game: GameRow) -> Self {
        Self {
            id: game.id,
            title: game.title,
            genre: game.genre,
            price: f64::from(game.price_minor) / 100.0,
            rating: f64::from(game.rating_centi) / 100.0,
            description: game.description,
            image_url: game.image_url,
            hero_image: game.hero_image,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StorePage<T> {
    content: Vec<T>,
    page: i32,
    size: i32,
    total_elements: i32,
    total_pages: i32,
}

#[derive(Serialize)]
struct StoreError {
    code: &'static str,
    message: &'static str,
}

/// Returns `None` for paths this module does not own.
pub(super) async fn handle(
    request: &mut Request,
    env: &Env,
    path: &str,
) -> Result<Option<Response>> {
    let Some((kind, id, opaque_id)) = route(path) else {
        return Ok(None);
    };
    let origin = request.headers().get("Origin")?;
    if !super::request_origin_allowed(origin.as_deref(), env) {
        return super::api_error(
            origin.as_deref(),
            403,
            "ORIGIN_NOT_ALLOWED",
            "origem não permitida",
        )
        .map(Some);
    }

    if request.method() == Method::Options {
        let methods = match kind {
            "games" => "GET, POST, PUT, DELETE, OPTIONS",
            "wishlist" => "GET, POST, DELETE, OPTIONS",
            _ => "GET, POST, OPTIONS",
        };
        return super::api_preflight(origin.as_deref(), methods).map(Some);
    }

    let result = match (kind, id, request.method()) {
        ("games", None, Method::Get) => list_games(&request, env).await,
        ("game-sync", None, Method::Post) => sync_rawg(&request, env).await,
        ("game", Some(id), Method::Get) => get_game(&request, env, id).await,
        ("game-add", None, Method::Post) => write_game(request, env, None).await,
        ("game", Some(id), Method::Put) => write_game(request, env, Some(id)).await,
        ("game", Some(id), Method::Delete) => delete_game(&request, env, id).await,
        ("wishlist", None, Method::Get) => list_wishlist(&request, env).await,
        ("wishlist-game", Some(id), Method::Post) => add_wishlist(&request, env, id).await,
        ("wishlist-game", Some(id), Method::Delete) => remove_wishlist(&request, env, id).await,
        ("orders-checkout", None, Method::Post) => checkout(request, env).await,
        ("orders", None, Method::Get) => list_orders(&request, env).await,
        ("order", _, Method::Get) => match opaque_id.as_deref() {
            Some(id) => get_order(&request, env, id).await,
            None => error_response(
                origin.as_deref(),
                404,
                "ORDER_NOT_FOUND",
                "pedido não encontrado",
            ),
        },
        ("rewards", None, Method::Get) => get_rewards(&request, env).await,
        ("purchases", None, Method::Get) => list_purchases(&request, env).await,
        _ => error_response(
            origin.as_deref(),
            405,
            "METHOD_NOT_ALLOWED",
            "método não permitido",
        ),
    };
    result.map(Some)
}

fn route(path: &str) -> Option<(&'static str, Option<i32>, Option<String>)> {
    if path == "/games/all" {
        return Some(("games", None, None));
    }
    if path == "/games/add" {
        return Some(("game-add", None, None));
    }
    if path == "/games/sync/rawg" {
        return Some(("game-sync", None, None));
    }
    if path == "/wishlist/me" {
        return Some(("wishlist", None, None));
    }
    if path == "/orders/checkout" {
        return Some(("orders-checkout", None, None));
    }
    if path == "/orders/me" {
        return Some(("orders", None, None));
    }
    if path == "/rewards/me" {
        return Some(("rewards", None, None));
    }
    if path == "/purchases/me" {
        return Some(("purchases", None, None));
    }
    if let Some(id) = path.strip_prefix("/orders/") {
        if !id.is_empty() && !id.contains('/') && id.len() <= 64 {
            return Some(("order", None, Some(id.to_owned())));
        }
    }
    if let Some(id) = path.strip_prefix("/games/find/") {
        return id
            .parse::<i32>()
            .ok()
            .filter(|id| *id > 0)
            .map(|id| ("game", Some(id), None));
    }
    if let Some(id) = path.strip_prefix("/games/") {
        return id
            .parse::<i32>()
            .ok()
            .filter(|id| *id > 0)
            .map(|id| ("game", Some(id), None));
    }
    if let Some(id) = path.strip_prefix("/wishlist/") {
        return id
            .parse::<i32>()
            .ok()
            .filter(|id| *id > 0)
            .map(|id| ("wishlist-game", Some(id), None));
    }
    None
}

async fn list_games(request: &Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let query = match request.query::<GamesQuery>() {
        Ok(query) => query,
        Err(_) => {
            return error_response(origin.as_deref(), 400, "INVALID_QUERY", "filtros inválidos");
        }
    };
    let page = query.page.unwrap_or(0);
    let size = query.size.unwrap_or(20);
    if page < 0
        || !(1..=100).contains(&size)
        || query
            .sort
            .as_deref()
            .is_some_and(|sort| !matches!(sort, "title,asc" | "title,desc" | "id,asc" | "id,desc"))
    {
        return error_response(
            origin.as_deref(),
            400,
            "INVALID_PAGINATION",
            "página ou ordenação inválida",
        );
    }
    let q = query
        .q
        .unwrap_or_default()
        .trim()
        .chars()
        .take(160)
        .collect::<String>();
    let genre = query
        .genre
        .unwrap_or_default()
        .trim()
        .chars()
        .take(80)
        .collect::<String>();
    let page_offset = page.saturating_mul(size);
    let q_bind = D1Type::Text(&q);
    let genre_bind = D1Type::Text(&genre);
    let limit_bind = D1Type::Integer(size);
    let offset_bind = D1Type::Integer(page_offset);
    let database = env.d1("DB")?;
    let sort = match query.sort.as_deref() {
        Some("title,desc") => "title COLLATE NOCASE DESC, id DESC",
        Some("id,asc") => "id ASC",
        Some("id,desc") => "id DESC",
        _ => "title COLLATE NOCASE ASC, id ASC",
    };
    let sql = format!(
        "SELECT id, title, genre, price_minor, rating_centi, description, image_url, hero_image FROM store_games WHERE status = 'published' AND (?1 = '' OR lower(title) LIKE '%' || lower(?1) || '%') AND (?2 = '' OR instr(',' || lower(replace(genre, ', ', ',')) || ',', ',' || lower(?2) || ',') > 0) ORDER BY {sort} LIMIT ?3 OFFSET ?4"
    );
    let games = database
        .prepare(&sql)
        .bind_refs([&q_bind, &genre_bind, &limit_bind, &offset_bind])?
        .all()
        .await?
        .results::<GameRow>()?
        .into_iter()
        .map(GameResponse::from)
        .collect::<Vec<_>>();
    let count = database.prepare("SELECT COUNT(*) AS total FROM store_games WHERE status = 'published' AND (?1 = '' OR lower(title) LIKE '%' || lower(?1) || '%') AND (?2 = '' OR instr(',' || lower(replace(genre, ', ', ',')) || ',', ',' || lower(?2) || ',') > 0)")
        .bind_refs([&q_bind, &genre_bind])?
        .first::<CountRow>(None).await?.map(|row| row.total).unwrap_or(0);
    let body = StorePage {
        content: games,
        page,
        size,
        total_elements: count,
        total_pages: if count == 0 {
            0
        } else {
            (count + size - 1) / size
        },
    };
    json_response(origin.as_deref(), 200, &body)
}

async fn get_game(request: &Request, env: &Env, id: i32) -> Result<Response> {
    let origin = origin(request)?;
    let id_bind = D1Type::Integer(id);
    let game = env.d1("DB")?.prepare("SELECT id, title, genre, price_minor, rating_centi, description, image_url, hero_image FROM store_games WHERE id = ?1 AND status = 'published'")
        .bind_refs([&id_bind])?.first::<GameRow>(None).await?;
    match game {
        Some(game) => json_response(origin.as_deref(), 200, &GameResponse::from(game)),
        None => error_response(
            origin.as_deref(),
            404,
            "GAME_NOT_FOUND",
            "jogo não encontrado",
        ),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameInput {
    title: String,
    genre: GenreInput,
    price: serde_json::Number,
    rating: Option<serde_json::Number>,
    description: String,
    image_url: String,
    hero_image: String,
}

async fn write_game(request: &mut Request, env: &Env, id: Option<i32>) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    if !user.active || !user.account.roles.contains(&SiteRole::SiteAdmin) {
        return error_response(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    if !super::csrf_is_valid(request, &user)? {
        return error_response(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !super::is_json_request(request)? {
        return error_response(
            origin.as_deref(),
            415,
            "JSON_REQUIRED",
            "o corpo deve ser JSON",
        );
    }
    let bytes = request.bytes().await?;
    let input = match (bytes.len() <= MAX_GAME_INPUT_BYTES)
        .then(|| serde_json::from_slice::<GameInput>(&bytes))
        .transpose()
    {
        Ok(Some(input)) => input,
        _ => {
            return error_response(
                origin.as_deref(),
                400,
                "INVALID_GAME",
                "dados do jogo inválidos",
            );
        }
    };
    let title = input.title.trim();
    let genre = input.genre.normalize();
    let description = input.description.trim();
    let Some(price_minor) = decimal_minor(&input.price, 10_000_000) else {
        return error_response(origin.as_deref(), 400, "INVALID_PRICE", "preço inválido");
    };
    let Some(rating_centi) = input
        .rating
        .as_ref()
        .map(|rating| decimal_minor(rating, 500))
        .unwrap_or(Some(0))
    else {
        return error_response(
            origin.as_deref(),
            400,
            "INVALID_RATING",
            "avaliação inválida",
        );
    };
    if title.is_empty()
        || title.chars().count() > 160
        || genre.chars().count() > 500
        || description.chars().count() > 12_000
        || !valid_image_url(&input.image_url)
        || !valid_image_url(&input.hero_image)
    {
        return error_response(
            origin.as_deref(),
            400,
            "INVALID_GAME",
            "dados do jogo inválidos",
        );
    }
    let title_bind = D1Type::Text(title);
    let title_key = title.to_lowercase();
    let title_key_bind = D1Type::Text(&title_key);
    let genre_bind = D1Type::Text(&genre);
    let price_bind = D1Type::Integer(price_minor);
    let rating_bind = D1Type::Integer(rating_centi);
    let description_bind = D1Type::Text(description);
    let image_bind = D1Type::Text(input.image_url.trim());
    let hero_bind = D1Type::Text(input.hero_image.trim());
    let database = env.d1("DB")?;
    let title_conflict = if let Some(id) = id {
        let excluded_id = D1Type::Integer(id);
        database.prepare("SELECT id FROM store_games WHERE status = 'published' AND title_key = ?1 AND id <> ?2 LIMIT 1")
            .bind_refs([&title_key_bind, &excluded_id])?.first::<i32>(Some("id")).await?.is_some()
    } else {
        database
            .prepare(
                "SELECT id FROM store_games WHERE status = 'published' AND title_key = ?1 LIMIT 1",
            )
            .bind_refs([&title_key_bind])?
            .first::<i32>(Some("id"))
            .await?
            .is_some()
    };
    if title_conflict {
        return error_response(
            origin.as_deref(),
            409,
            "DUPLICATE_GAME_TITLE",
            "já existe um jogo publicado com esse título",
        );
    }
    if let Some(id) = id {
        let id_bind = D1Type::Integer(id);
        let update_result = database.prepare("UPDATE store_games SET title = ?1, title_key = ?2, genre = ?3, price_minor = ?4, rating_centi = ?5, description = ?6, image_url = ?7, hero_image = ?8, updated_at = CURRENT_TIMESTAMP WHERE id = ?9 AND status = 'published'")
            .bind_refs([&title_bind, &title_key_bind, &genre_bind, &price_bind, &rating_bind, &description_bind, &image_bind, &hero_bind, &id_bind])?.run().await;
        if let Err(error) = update_result {
            if is_duplicate_title_error(&error.to_string()) {
                return error_response(
                    origin.as_deref(),
                    409,
                    "DUPLICATE_GAME_TITLE",
                    "já existe um jogo publicado com esse título",
                );
            }
            return Err(error);
        }
        let game = database.prepare("SELECT id, title, genre, price_minor, rating_centi, description, image_url, hero_image FROM store_games WHERE id = ?1 AND status = 'published'")
            .bind_refs([&id_bind])?.first::<GameRow>(None).await?;
        return match game {
            Some(game) => json_response(origin.as_deref(), 200, &GameResponse::from(game)),
            None => error_response(
                origin.as_deref(),
                404,
                "GAME_NOT_FOUND",
                "jogo não encontrado",
            ),
        };
    }
    let inserted = match database.prepare("INSERT INTO store_games (title, title_key, genre, price_minor, rating_centi, description, image_url, hero_image) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) RETURNING id")
        .bind_refs([&title_bind, &title_key_bind, &genre_bind, &price_bind, &rating_bind, &description_bind, &image_bind, &hero_bind])?
        .first::<i32>(Some("id")).await {
        Ok(inserted) => inserted,
        Err(error) if is_duplicate_title_error(&error.to_string()) => {
            return error_response(origin.as_deref(), 409, "DUPLICATE_GAME_TITLE", "já existe um jogo publicado com esse título");
        }
        Err(error) => return Err(error),
    };
    let Some(inserted) = inserted else {
        return error_response(
            origin.as_deref(),
            500,
            "STORE_WRITE_FAILED",
            "não foi possível salvar o jogo",
        );
    };
    let id_bind = D1Type::Integer(inserted);
    let game = database.prepare("SELECT id, title, genre, price_minor, rating_centi, description, image_url, hero_image FROM store_games WHERE id = ?1")
        .bind_refs([&id_bind])?.first::<GameRow>(None).await?;
    match game {
        Some(game) => json_response(origin.as_deref(), 201, &GameResponse::from(game)),
        None => error_response(
            origin.as_deref(),
            500,
            "STORE_WRITE_FAILED",
            "não foi possível salvar o jogo",
        ),
    }
}

fn is_duplicate_title_error(message: &str) -> bool {
    message.contains("store_games_published_title")
        || message.contains("store_games.title")
        || message.contains("UNIQUE constraint failed")
}

async fn sync_rawg(request: &Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    if !user.active || !user.account.roles.contains(&SiteRole::SiteAdmin) {
        return error_response(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    if !super::csrf_is_valid(request, &user)? {
        return error_response(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    error_response(
        origin.as_deref(),
        501,
        "RAWG_SYNC_NOT_CONFIGURED",
        "a importação RAWG ainda não está configurada",
    )
}

#[derive(Deserialize)]
struct OrderRow {
    id: String,
    subtotal_minor: i32,
    points_redeemed: i32,
    discount_minor: i32,
    total_minor: i32,
    points_earned: i32,
    points_balance: i32,
    payment_method: String,
    payment_reference: String,
    status: String,
    created_at: String,
    already_owned_json: String,
}

#[derive(Deserialize)]
struct OrderItemRow {
    game_id: Option<i32>,
    title_snapshot: String,
    unit_price_minor: i32,
    image_url_snapshot: Option<String>,
}

#[derive(Deserialize)]
struct PurchaseRow {
    id: String,
    purchased_at: String,
    game_id: i32,
    title: String,
    genre: String,
    price_minor: i32,
    rating_centi: i32,
    description: String,
    image_url: String,
    hero_image: String,
}

#[derive(Deserialize)]
struct RewardRow {
    id: String,
    delta: i32,
    balance_after: i32,
    reason: String,
    order_id: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderItemResponse {
    game_id: Option<i32>,
    title: String,
    unit_price: f64,
    image_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderResponse {
    id: String,
    subtotal: f64,
    points_redeemed: i32,
    discount: f64,
    total: f64,
    points_earned: i32,
    points_balance: i32,
    payment_method: String,
    payment_reference: String,
    status: String,
    created_at: String,
    items: Vec<OrderItemResponse>,
    already_owned: Vec<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PurchaseResponse {
    id: String,
    purchase_date: String,
    game: GameResponse,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RewardResponse {
    id: String,
    delta: i32,
    balance_after: i32,
    reason: String,
    order_id: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
struct RewardsSummary {
    balance: i32,
    worth: f64,
    transactions: Vec<RewardResponse>,
}

fn decimal_minor(value: &serde_json::Number, max: i32) -> Option<i32> {
    let text = value.to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    if whole.starts_with('-')
        || whole.is_empty()
        || fraction.len() > 2
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<i64>().ok()?;
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().ok()? * 10,
        2 => fraction.parse::<i64>().ok()?,
        _ => return None,
    };
    let result = whole.checked_mul(100)?.checked_add(fraction)?;
    (result <= i64::from(max)).then_some(result as i32)
}

fn valid_image_url(value: &str) -> bool {
    let value = value.trim();
    value.len() <= 2048 && value.starts_with("https://") && !value.chars().any(char::is_control)
}

async fn delete_game(request: &Request, env: &Env, id: i32) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    if !user.active || !user.account.roles.contains(&SiteRole::SiteAdmin) {
        return error_response(origin.as_deref(), 403, "FORBIDDEN", "acesso negado");
    }
    if !super::csrf_is_valid(request, &user)? {
        return error_response(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let id_bind = D1Type::Integer(id);
    let result = env.d1("DB")?.prepare("UPDATE store_games SET status = 'archived', updated_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = 'published' RETURNING id")
        .bind_refs([&id_bind])?.first::<i32>(Some("id")).await?;
    match result {
        Some(_) => json_response(origin.as_deref(), 200, &json!({ "ok": true })),
        None => error_response(
            origin.as_deref(),
            404,
            "GAME_NOT_FOUND",
            "jogo não encontrado",
        ),
    }
}

async fn list_wishlist(request: &Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    let account = D1Type::Text(&user.account.id);
    let games = env.d1("DB")?.prepare("SELECT g.id, g.title, g.genre, g.price_minor, g.rating_centi, g.description, g.image_url, g.hero_image FROM store_wishlist w JOIN store_games g ON g.id = w.game_id WHERE w.account_id = ?1 AND g.status = 'published' ORDER BY w.created_at DESC, w.game_id DESC")
        .bind_refs([&account])?.all().await?.results::<GameRow>()?
        .into_iter().map(GameResponse::from).collect::<Vec<_>>();
    json_response(origin.as_deref(), 200, &games)
}

async fn add_wishlist(request: &Request, env: &Env, id: i32) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    if !super::csrf_is_valid(request, &user)? {
        return error_response(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let account = D1Type::Text(&user.account.id);
    let game = D1Type::Integer(id);
    let inserted = env.d1("DB")?.prepare("INSERT INTO store_wishlist (account_id, game_id) SELECT ?1, id FROM store_games WHERE id = ?2 AND status = 'published' ON CONFLICT(account_id, game_id) DO NOTHING RETURNING game_id AS id")
        .bind_refs([&account, &game])?.first::<i32>(Some("id")).await?;
    let existing = if inserted.is_none() {
        env.d1("DB")?
            .prepare("SELECT id FROM store_games WHERE id = ?1 AND status = 'published'")
            .bind_refs([&game])?
            .first::<i32>(Some("id"))
            .await?
            .is_some()
    } else {
        true
    };
    if !existing {
        return error_response(
            origin.as_deref(),
            404,
            "GAME_NOT_FOUND",
            "jogo não encontrado",
        );
    }
    let row = env.d1("DB")?.prepare("SELECT id, title, genre, price_minor, rating_centi, description, image_url, hero_image FROM store_games WHERE id = ?1")
        .bind_refs([&game])?.first::<GameRow>(None).await?;
    match row {
        Some(game) => json_response(origin.as_deref(), 200, &GameResponse::from(game)),
        None => error_response(
            origin.as_deref(),
            404,
            "GAME_NOT_FOUND",
            "jogo não encontrado",
        ),
    }
}

async fn remove_wishlist(request: &Request, env: &Env, id: i32) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    if !super::csrf_is_valid(request, &user)? {
        return error_response(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    let account = D1Type::Text(&user.account.id);
    let game = D1Type::Integer(id);
    env.d1("DB")?
        .prepare("DELETE FROM store_wishlist WHERE account_id = ?1 AND game_id = ?2")
        .bind_refs([&account, &game])?
        .run()
        .await?;
    json_response(origin.as_deref(), 200, &json!({ "ok": true }))
}

async fn checkout(request: &mut Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para finalizar a compra",
        );
    };
    if !user.active {
        return error_response(
            origin.as_deref(),
            403,
            "ACCOUNT_INACTIVE",
            "conta indisponível",
        );
    }
    if !super::csrf_is_valid(request, &user)? {
        return error_response(
            origin.as_deref(),
            403,
            "CSRF_INVALID",
            "sessão inválida; atualize a página",
        );
    }
    if !super::is_json_request(request)? {
        return error_response(
            origin.as_deref(),
            415,
            "JSON_REQUIRED",
            "o corpo deve ser JSON",
        );
    }
    let body = request.bytes().await?;
    let input = match (body.len() <= 16 * 1024)
        .then(|| serde_json::from_slice::<CheckoutInput>(&body))
        .transpose()
    {
        Ok(Some(input)) => input,
        _ => {
            return error_response(
                origin.as_deref(),
                400,
                "INVALID_CHECKOUT",
                "dados da compra inválidos",
            );
        }
    };
    if input.game_ids.is_empty()
        || input.game_ids.len() > 100
        || !matches!(input.payment_method.as_str(), "CARD" | "STRIPE" | "PAYFLEX")
        || input.game_ids.iter().any(|id| *id <= 0)
    {
        return error_response(
            origin.as_deref(),
            400,
            "INVALID_CHECKOUT",
            "dados da compra inválidos",
        );
    }
    let provided_idempotency_key = request.headers().get("Idempotency-Key")?;
    if provided_idempotency_key.as_deref().is_some_and(|key| {
        !(8..=128).contains(&key.len())
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    }) {
        return error_response(
            origin.as_deref(),
            400,
            "INVALID_IDEMPOTENCY_KEY",
            "chave de repetição inválida",
        );
    }
    let mut game_ids = input.game_ids;
    game_ids.sort_unstable();
    game_ids.dedup();
    let request_fingerprint = format!(
        "{}|{}|{}",
        game_ids
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(","),
        input.payment_method,
        input.redeem_points
    );
    let idempotency_key = provided_idempotency_key
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let account_id = D1Type::Text(&user.account.id);
    let database = env.d1("DB")?;
    if provided_idempotency_key.is_some() {
        if let Some(response) = replay_checkout(
            &database,
            &user.account.id,
            &idempotency_key,
            &request_fingerprint,
            origin.as_deref(),
        )
        .await?
        {
            return Ok(response);
        }
    }
    let mut new_games = Vec::new();
    let mut already_owned = Vec::new();
    for game_id in game_ids {
        let id = D1Type::Integer(game_id);
        let game = database.prepare("SELECT g.id, g.title, g.genre, g.price_minor, g.rating_centi, g.description, g.image_url, g.hero_image FROM store_games g WHERE g.id = ?1 AND g.status = 'published'")
            .bind_refs([&id])?.first::<GameRow>(None).await?;
        let Some(game) = game else {
            return error_response(
                origin.as_deref(),
                404,
                "GAME_NOT_FOUND",
                "um dos jogos não está mais disponível",
            );
        };
        let owned = database
            .prepare("SELECT id FROM store_purchases WHERE account_id = ?1 AND game_id = ?2")
            .bind_refs([&account_id, &id])?
            .first::<String>(Some("id"))
            .await?
            .is_some();
        if owned {
            already_owned.push(game_id);
        } else {
            new_games.push(game);
        }
    }
    if new_games.is_empty() {
        return error_response(
            origin.as_deref(),
            409,
            "ALREADY_OWNED",
            "sua biblioteca já contém esses jogos",
        );
    }
    let subtotal_minor = new_games
        .iter()
        .try_fold(0_i32, |sum, game| sum.checked_add(game.price_minor));
    let Some(subtotal_minor) = subtotal_minor else {
        return error_response(
            origin.as_deref(),
            400,
            "CART_TOTAL_INVALID",
            "total da compra inválido",
        );
    };
    let current_balance = database.prepare("SELECT COALESCE(SUM(delta), 0) AS balance FROM store_reward_transactions WHERE account_id = ?1")
        .bind_refs([&account_id])?.first::<BalanceRow>(None).await?.map(|row| row.balance).unwrap_or(0);
    let points_redeemed = if input.redeem_points {
        (current_balance.max(0) / 100 * 100).min(subtotal_minor / 100 * 100)
    } else {
        0
    };
    let discount_minor = points_redeemed;
    let total_minor = subtotal_minor - discount_minor;
    let points_earned = total_minor / 10;
    let points_balance = current_balance - points_redeemed + points_earned;
    let order_id = uuid::Uuid::new_v4().to_string();
    let payment_reference = format!(
        "DEMO-{}",
        uuid::Uuid::new_v4().simple().to_string().to_uppercase()
    );
    let id = D1Type::Text(&order_id);
    let subtotal = D1Type::Integer(subtotal_minor);
    let redeemed = D1Type::Integer(points_redeemed);
    let discount = D1Type::Integer(discount_minor);
    let total = D1Type::Integer(total_minor);
    let earned = D1Type::Integer(points_earned);
    let method = D1Type::Text(&input.payment_method);
    let reference = D1Type::Text(&payment_reference);
    let account = D1Type::Text(&user.account.id);
    let idempotency = D1Type::Text(&idempotency_key);
    let fingerprint = D1Type::Text(&request_fingerprint);
    let already_owned_json =
        serde_json::to_string(&already_owned).unwrap_or_else(|_| "[]".to_owned());
    let owned_json = D1Type::Text(&already_owned_json);
    let balance_after = D1Type::Integer(points_balance);
    let mut statements = vec![database.prepare("INSERT INTO store_orders (id, account_id, subtotal_minor, points_redeemed, discount_minor, total_minor, points_earned, points_balance, payment_method, payment_reference, status, already_owned_json, idempotency_key, request_fingerprint) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'PAID', ?11, ?12, ?13)")
        .bind_refs([&id, &account, &subtotal, &redeemed, &discount, &total, &earned, &balance_after, &method, &reference, &owned_json, &idempotency, &fingerprint])?];
    for game in &new_games {
        let game_id = D1Type::Integer(game.id);
        let title = D1Type::Text(&game.title);
        let price = D1Type::Integer(game.price_minor);
        let image = D1Type::Text(&game.image_url);
        statements.push(database.prepare("INSERT INTO store_order_items (order_id, game_id, title_snapshot, unit_price_minor, image_url_snapshot) VALUES (?1, ?2, ?3, ?4, ?5)")
            .bind_refs([&id, &game_id, &title, &price, &image])?);
        let purchase_id_string = uuid::Uuid::new_v4().to_string();
        let purchase_id = D1Type::Text(&purchase_id_string);
        statements.push(database.prepare("INSERT INTO store_purchases (id, account_id, game_id, order_id) VALUES (?1, ?2, ?3, ?4)")
            .bind_refs([&purchase_id, &account, &game_id, &id])?);
    }
    if points_redeemed > 0 {
        let reward_id_string = uuid::Uuid::new_v4().to_string();
        let reward_id = D1Type::Text(&reward_id_string);
        let delta = D1Type::Integer(-points_redeemed);
        let balance = D1Type::Integer(current_balance - points_redeemed);
        statements.push(database.prepare("INSERT INTO store_reward_transactions (id, account_id, delta, balance_after, reason, order_id) VALUES (?1, ?2, ?3, ?4, 'REDEEM', ?5)")
            .bind_refs([&reward_id, &account, &delta, &balance, &id])?);
    }
    if points_earned > 0 {
        let reward_id_string = uuid::Uuid::new_v4().to_string();
        let reward_id = D1Type::Text(&reward_id_string);
        let delta = D1Type::Integer(points_earned);
        let balance = D1Type::Integer(points_balance);
        statements.push(database.prepare("INSERT INTO store_reward_transactions (id, account_id, delta, balance_after, reason, order_id) VALUES (?1, ?2, ?3, ?4, 'EARN', ?5)")
            .bind_refs([&reward_id, &account, &delta, &balance, &id])?);
    }
    if let Err(error) = database.batch(statements).await {
        if provided_idempotency_key.is_some() {
            if let Some(response) = replay_checkout(
                &database,
                &user.account.id,
                &idempotency_key,
                &request_fingerprint,
                origin.as_deref(),
            )
            .await?
            {
                return Ok(response);
            }
        }
        if !is_checkout_conflict_error(&error.to_string()) {
            return Err(error);
        }
        return error_response(
            origin.as_deref(),
            409,
            "CHECKOUT_CONFLICT",
            "a compra mudou enquanto era processada; atualize a página",
        );
    }
    let order = load_order(&database, &user.account.id, &order_id).await?;
    match order {
        Some(order) => json_response(origin.as_deref(), 201, &order),
        None => error_response(
            origin.as_deref(),
            500,
            "ORDER_READ_FAILED",
            "a compra foi registrada, mas o recibo não pôde ser carregado",
        ),
    }
}

#[derive(Deserialize)]
struct IdempotencyRow {
    id: String,
    request_fingerprint: Option<String>,
}

async fn replay_checkout(
    database: &D1Database,
    account_id: &str,
    idempotency_key: &str,
    request_fingerprint: &str,
    origin: Option<&str>,
) -> Result<Option<Response>> {
    let account = D1Type::Text(account_id);
    let key = D1Type::Text(idempotency_key);
    let record = database.prepare("SELECT id, request_fingerprint FROM store_orders WHERE account_id = ?1 AND idempotency_key = ?2")
        .bind_refs([&account, &key])?.first::<IdempotencyRow>(None).await?;
    let Some(record) = record else {
        return Ok(None);
    };
    if record.request_fingerprint.as_deref() != Some(request_fingerprint) {
        return error_response(
            origin,
            409,
            "IDEMPOTENCY_KEY_REUSED",
            "a chave já foi usada para outra compra",
        )
        .map(Some);
    }
    match load_order(database, account_id, &record.id).await? {
        Some(order) => json_response(origin, 200, &order).map(Some),
        None => error_response(
            origin,
            500,
            "ORDER_READ_FAILED",
            "o recibo da compra não pôde ser carregado",
        )
        .map(Some),
    }
}

fn is_checkout_conflict_error(message: &str) -> bool {
    message.contains("UNIQUE constraint failed")
        || message.contains("store_reward_balance_")
        || message.contains("store_reward_transactions.account_id")
}

#[derive(Deserialize)]
struct BalanceRow {
    balance: i32,
}

async fn list_orders(request: &Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    let account = D1Type::Text(&user.account.id);
    let database = env.d1("DB")?;
    let rows = database.prepare("SELECT id, subtotal_minor, points_redeemed, discount_minor, total_minor, points_earned, points_balance, payment_method, payment_reference, status, created_at, already_owned_json FROM store_orders WHERE account_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 100")
        .bind_refs([&account])?.all().await?.results::<OrderRow>()?;
    let mut orders = Vec::with_capacity(rows.len());
    for row in rows {
        orders.push(order_response(&database, row).await?);
    }
    json_response(origin.as_deref(), 200, &orders)
}

async fn get_order(request: &Request, env: &Env, id: &str) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    let database = env.d1("DB")?;
    match load_order(&database, &user.account.id, id).await? {
        Some(order) => json_response(origin.as_deref(), 200, &order),
        None => error_response(
            origin.as_deref(),
            404,
            "ORDER_NOT_FOUND",
            "pedido não encontrado",
        ),
    }
}

async fn load_order(
    database: &D1Database,
    account_id: &str,
    id: &str,
) -> Result<Option<OrderResponse>> {
    let account = D1Type::Text(account_id);
    let order_id = D1Type::Text(id);
    let row = database.prepare("SELECT id, subtotal_minor, points_redeemed, discount_minor, total_minor, points_earned, points_balance, payment_method, payment_reference, status, created_at, already_owned_json FROM store_orders WHERE account_id = ?1 AND id = ?2")
        .bind_refs([&account, &order_id])?.first::<OrderRow>(None).await?;
    match row {
        Some(row) => Ok(Some(order_response(database, row).await?)),
        None => Ok(None),
    }
}

async fn order_response(database: &D1Database, row: OrderRow) -> Result<OrderResponse> {
    let id = D1Type::Text(&row.id);
    let items = database.prepare("SELECT game_id, title_snapshot, unit_price_minor, image_url_snapshot FROM store_order_items WHERE order_id = ?1 ORDER BY title_snapshot COLLATE NOCASE")
        .bind_refs([&id])?.all().await?.results::<OrderItemRow>()?.into_iter().map(|item| OrderItemResponse {
            game_id: item.game_id,
            title: item.title_snapshot,
            unit_price: f64::from(item.unit_price_minor) / 100.0,
            image_url: item.image_url_snapshot,
        }).collect();
    let already_owned =
        serde_json::from_str::<Vec<i32>>(&row.already_owned_json).unwrap_or_default();
    Ok(OrderResponse {
        id: row.id,
        subtotal: f64::from(row.subtotal_minor) / 100.0,
        points_redeemed: row.points_redeemed,
        discount: f64::from(row.discount_minor) / 100.0,
        total: f64::from(row.total_minor) / 100.0,
        points_earned: row.points_earned,
        points_balance: row.points_balance,
        payment_method: row.payment_method,
        payment_reference: row.payment_reference,
        status: row.status,
        created_at: row.created_at,
        items,
        already_owned,
    })
}

async fn list_purchases(request: &Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    let account = D1Type::Text(&user.account.id);
    let rows = env.d1("DB")?.prepare("SELECT p.id, p.purchased_at, g.id AS game_id, g.title, g.genre, g.price_minor, g.rating_centi, g.description, g.image_url, g.hero_image FROM store_purchases p JOIN store_games g ON g.id = p.game_id WHERE p.account_id = ?1 ORDER BY p.purchased_at DESC, p.id DESC")
        .bind_refs([&account])?.all().await?.results::<PurchaseRow>()?;
    let purchases = rows
        .into_iter()
        .map(|row| PurchaseResponse {
            id: row.id,
            purchase_date: row.purchased_at,
            game: GameResponse {
                id: row.game_id,
                title: row.title,
                genre: row.genre,
                price: f64::from(row.price_minor) / 100.0,
                rating: f64::from(row.rating_centi) / 100.0,
                description: row.description,
                image_url: row.image_url,
                hero_image: row.hero_image,
            },
        })
        .collect::<Vec<_>>();
    json_response(origin.as_deref(), 200, &purchases)
}

async fn get_rewards(request: &Request, env: &Env) -> Result<Response> {
    let origin = origin(request)?;
    let Some(user) = super::authenticated_user(request, env).await? else {
        return error_response(
            origin.as_deref(),
            401,
            "AUTH_REQUIRED",
            "entre para continuar",
        );
    };
    let account = D1Type::Text(&user.account.id);
    let database = env.d1("DB")?;
    let balance = database.prepare("SELECT COALESCE(SUM(delta), 0) AS balance FROM store_reward_transactions WHERE account_id = ?1")
        .bind_refs([&account])?.first::<BalanceRow>(None).await?.map(|row| row.balance).unwrap_or(0);
    let rows = database.prepare("SELECT id, delta, balance_after, reason, order_id, created_at FROM store_reward_transactions WHERE account_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 100")
        .bind_refs([&account])?.all().await?.results::<RewardRow>()?;
    let transactions = rows
        .into_iter()
        .map(|row| RewardResponse {
            id: row.id,
            delta: row.delta,
            balance_after: row.balance_after,
            reason: row.reason,
            order_id: row.order_id,
            created_at: row.created_at,
        })
        .collect();
    json_response(
        origin.as_deref(),
        200,
        &RewardsSummary {
            balance,
            worth: f64::from(balance) / 100.0,
            transactions,
        },
    )
}

fn origin(request: &Request) -> Result<Option<String>> {
    request.headers().get("Origin")
}

fn json_response<T: Serialize>(origin: Option<&str>, status: u16, body: &T) -> Result<Response> {
    let mut response = Response::from_json(body)?.with_status(status);
    super::api_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

fn error_response(
    origin: Option<&str>,
    status: u16,
    code: &'static str,
    message: &'static str,
) -> Result<Response> {
    let mut response = Response::from_json(&StoreError { code, message })?.with_status(status);
    super::api_cors_headers(&mut response, origin)?;
    response.headers_mut().set("Cache-Control", "no-store")?;
    Ok(response)
}

#[cfg(test)]
mod coverage_tests {
    use super::{
        GenreInput, decimal_minor, is_checkout_conflict_error, is_duplicate_title_error, route,
        valid_image_url,
    };
    use serde_json::json;

    #[test]
    fn routes_accept_only_valid_resource_identifiers() {
        assert_eq!(route("/games/all"), Some(("games", None, None)));
        assert_eq!(route("/games/find/42"), Some(("game", Some(42), None)));
        assert_eq!(route("/games/42"), Some(("game", Some(42), None)));
        assert_eq!(
            route("/wishlist/42"),
            Some(("wishlist-game", Some(42), None))
        );
        assert_eq!(
            route("/orders/order-1"),
            Some(("order", None, Some("order-1".into())))
        );
        for path in [
            "/games/0",
            "/games/-1",
            "/games/2147483648",
            "/orders/a/b",
            "/orders/",
            "/unknown",
        ] {
            assert!(route(path).is_none(), "{path}");
        }
    }

    #[test]
    fn money_conversion_preserves_cents_and_enforces_limits() {
        for (value, expected) in [
            (json!(0), Some(0)),
            (json!(12), Some(1200)),
            (json!(1.2), Some(120)),
            (json!(1.29), Some(129)),
            (json!(-1), None),
            (json!(1.234), None),
            (json!(100), None),
        ] {
            assert_eq!(
                decimal_minor(value.as_number().unwrap(), 9999),
                expected,
                "{value}"
            );
        }
    }

    #[test]
    fn catalog_input_normalizes_genres_and_rejects_unsafe_urls() {
        assert_eq!(
            GenreInput::Text(" Indie, RPG, indie, ,RPG ".into()).normalize(),
            "Indie, RPG"
        );
        assert_eq!(
            GenreInput::List(vec!["Action".into(), " action ".into()]).normalize(),
            "Action"
        );
        assert!(valid_image_url("https://example.com/cover.png"));
        for url in [
            "http://example.com/a",
            "javascript:alert(1)",
            "https://example.com/\nunsafe",
        ] {
            assert!(!valid_image_url(url), "{url}");
        }
        assert!(is_duplicate_title_error("UNIQUE constraint failed"));
        assert!(!is_duplicate_title_error("connection failed"));
        assert!(is_checkout_conflict_error("store_reward_balance_check"));
        assert!(!is_checkout_conflict_error("connection failed"));
    }
}
