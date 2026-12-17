//! Tipos compartilhados de catálogo; não implementa a loja nesta issue.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ListingId(Uuid);

impl ListingId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ListingId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ListingState {
    Draft,
    Published,
    Removed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_defaults_are_generated() {
        let first = ListingId::new();
        let second = ListingId::default();
        assert_ne!(first, second);
        assert_eq!(
            serde_json::from_str::<ListingId>(&serde_json::to_string(&first).unwrap()).unwrap(),
            first
        );
    }
}
