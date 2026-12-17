//! Tipos compartilhados de rede social e comunidade; não implementa publicação de produto.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct PostId(Uuid);

impl PostId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for PostId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PostVisibility {
    Public,
    Unlisted,
    Private,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_defaults_are_generated() {
        let first = PostId::new();
        let second = PostId::default();
        assert_ne!(first, second);
        assert_eq!(
            serde_json::from_str::<PostId>(&serde_json::to_string(&first).unwrap()).unwrap(),
            first
        );
    }
}
