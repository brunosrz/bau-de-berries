//! Catálogo dos aplicativos do ecossistema Baú de Berries.
use serde_json::{Value, json};

pub(super) fn apps(language: &str, category: Option<&str>) -> Vec<Value> {
    let catalog = match language.split('-').next().unwrap_or("en") {
        "pt" => include_str!("../../../../packages/i18n/messages/pt.json"),
        "es" => include_str!("../../../../packages/i18n/messages/es.json"),
        _ => include_str!("../../../../packages/i18n/messages/en.json"),
    };
    let messages: Value = serde_json::from_str(catalog).unwrap_or(Value::Null);
    let descriptions = [
        "social_catalog_community",
        "social_catalog_social",
        "social_catalog_store",
    ]
    .map(|key| messages[key].as_str().unwrap_or("").to_owned());
    [
        (
            "community",
            "Baú de Berries",
            "https://www.baudeberries.com/",
            "social",
        ),
        (
            "social",
            "Baú de Berries Social",
            "https://social.baudeberries.com/",
            "social",
        ),
        (
            "store",
            "Baú de Berries Loja",
            "https://loja.baudeberries.com/",
            "games",
        ),
    ]
    .into_iter()
    .zip(descriptions)
    .filter(|((_, _, _, kind), _)| category.is_none_or(|c| c == *kind))
    .map(|((id, title, url, kind), description)| {
        json!({
            "id":id, "title":title, "url":url, "category":kind, "description":description,
            "logo":"https://www.baudeberries.com/favicon-192x192.png"
        })
    })
    .collect()
}
