//! Tipos compartilhados de identidade; autenticação fica fora desta fundação.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct AccountId(Uuid);

impl AccountId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for AccountId {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_defaults_are_generated() {
        let first = AccountId::new();
        let second = AccountId::default();
        assert_ne!(first, second);
        assert_eq!(
            serde_json::from_str::<AccountId>(&serde_json::to_string(&first).unwrap()).unwrap(),
            first
        );
        assert_eq!(first.as_uuid().get_version_num(), 4);
    }
}
