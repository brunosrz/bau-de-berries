//! Contratos seguros para futuras transições de comércio, sem processar dinheiro.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationState {
    Pending,
    Completed,
    Failed,
}

#[derive(Debug, Error, Eq, PartialEq)]
pub enum TransitionError {
    #[error("transição de estado não permitida")]
    InvalidTransition,
}

pub fn transition(
    current: OperationState,
    next: OperationState,
) -> Result<OperationState, TransitionError> {
    match (current, next) {
        (OperationState::Pending, OperationState::Completed | OperationState::Failed) => Ok(next),
        _ => Err(TransitionError::InvalidTransition),
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    pub fn parse(value: impl Into<String>) -> Result<Self, TransitionError> {
        let value = value.into();
        if value.is_empty() || value.len() > 128 || value.trim() != value {
            return Err(TransitionError::InvalidTransition);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OperationId(Uuid);

impl OperationId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for OperationId {
    fn default() -> Self {
        Self::new()
    }
}

/// D1 statements para reclamar idempotência e transicionar estado com guarda.
/// O chamador deve executar statements dependentes no mesmo `D1Database::batch`.
pub const CLAIM_IDEMPOTENCY_SQL: &str = "INSERT INTO operation_records (idempotency_key, request_hash, state) VALUES (?1, ?2, 'pending') ON CONFLICT(idempotency_key) DO NOTHING";
pub const COMPLETE_OPERATION_SQL: &str = "UPDATE operation_records SET state = 'completed', response_json = ?2, updated_at = CURRENT_TIMESTAMP WHERE idempotency_key = ?1 AND state = 'pending' AND request_hash = ?3 RETURNING idempotency_key";
pub const FAIL_OPERATION_SQL: &str = "UPDATE operation_records SET state = 'failed', updated_at = CURRENT_TIMESTAMP WHERE idempotency_key = ?1 AND state = 'pending' AND request_hash = ?2 RETURNING idempotency_key";
pub const LOAD_OPERATION_SQL: &str =
    "SELECT request_hash, state, response_json FROM operation_records WHERE idempotency_key = ?1";
pub const MAX_STORED_RESPONSE_BYTES: usize = 65_536;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationRecord {
    pub request_hash: String,
    pub state: OperationState,
    pub response_json: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClaimResult {
    Claimed,
    Replay(OperationRecord),
    Conflict,
}

/// Comandos parametrizados para o adaptador D1. A claim é segura para retries;
/// uma chave reutilizada para payload diferente é conflito, nunca replay.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestHash(String);

impl RequestHash {
    pub fn parse(value: impl Into<String>) -> Result<Self, TransitionError> {
        let value = value.into();
        if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(TransitionError::InvalidTransition);
        }
        Ok(Self(value.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{
        IdempotencyKey, OperationId, OperationState, RequestHash, TransitionError, transition,
    };

    #[test]
    fn operation_ids_are_unique_and_expose_their_uuid() {
        let first = OperationId::new();
        let second = OperationId::default();
        assert_ne!(first, second);
        assert_eq!(first.as_uuid().get_version_num(), 4);
        assert_eq!(second.as_uuid().get_version_num(), 4);
    }

    #[test]
    fn pending_state_has_only_terminal_forward_transitions() {
        assert_eq!(
            transition(OperationState::Pending, OperationState::Completed),
            Ok(OperationState::Completed)
        );
        assert_eq!(
            transition(OperationState::Pending, OperationState::Failed),
            Ok(OperationState::Failed)
        );
        assert_eq!(
            transition(OperationState::Completed, OperationState::Completed),
            Err(TransitionError::InvalidTransition)
        );
        assert_eq!(
            transition(OperationState::Failed, OperationState::Pending),
            Err(TransitionError::InvalidTransition)
        );
    }

    #[test]
    fn idempotency_key_rejects_empty_long_and_whitespace_values() {
        assert!(IdempotencyKey::parse("key-1").is_ok());
        assert!(IdempotencyKey::parse("").is_err());
        assert!(IdempotencyKey::parse(" key ").is_err());
        assert!(IdempotencyKey::parse("x".repeat(129)).is_err());
    }

    #[test]
    fn request_hash_requires_exactly_64_hexadecimal_characters() {
        assert_eq!(
            RequestHash::parse("a".repeat(64)).unwrap().as_str(),
            "a".repeat(64)
        );
        assert!(RequestHash::parse("short").is_err());
        assert!(RequestHash::parse("g".repeat(64)).is_err());
    }

    #[test]
    fn idempotency_sql_rejects_reusing_a_key_for_another_payload() {
        assert!(super::COMPLETE_OPERATION_SQL.contains("request_hash = ?3"));
        assert!(super::FAIL_OPERATION_SQL.contains("request_hash = ?2"));
        assert!(super::CLAIM_IDEMPOTENCY_SQL.contains("ON CONFLICT(idempotency_key) DO NOTHING"));
    }

    #[test]
    fn operation_ids_are_generated_and_distinct() {
        assert_ne!(OperationId::new(), OperationId::new());
    }
}
