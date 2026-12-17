//! Tipos compartilhados do Compilado e podcast; sem funcionalidades editoriais.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct EditionId(Uuid);

impl EditionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for EditionId {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_defaults_are_generated() {
        let first = EditionId::new();
        let second = EditionId::default();
        assert_ne!(first, second);
        assert_eq!(
            serde_json::from_str::<EditionId>(&serde_json::to_string(&first).unwrap()).unwrap(),
            first
        );
    }
}
