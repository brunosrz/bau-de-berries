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
pub const COMPLETE_OPERATION_SQL: &str = "UPDATE operation_records SET state = 'completed', response_json = ?2, updated_at = CURRENT_TIMESTAMP WHERE idempotency_key = ?1 AND state = 'pending' RETURNING idempotency_key";

#[cfg(test)]
mod tests {
    use super::{IdempotencyKey, OperationId, OperationState, TransitionError, transition};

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
    fn operation_ids_are_generated_and_distinct() {
        assert_ne!(OperationId::new(), OperationId::new());
    }
}
