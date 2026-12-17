//! Adaptador mínimo D1 para operações idempotentes com statements parametrizados.
use commerce::{
    CLAIM_IDEMPOTENCY_SQL, COMPLETE_OPERATION_SQL, FAIL_OPERATION_SQL, IdempotencyKey,
    LOAD_OPERATION_SQL, MAX_STORED_RESPONSE_BYTES, OperationRecord, OperationState, RequestHash,
};
use worker::{D1Database, D1Type, Error as WorkerError};

#[derive(Debug)]
pub enum D1OperationError {
    Provider(WorkerError),
    InvalidRecord,
    TransitionConflict,
    ResponseTooLarge,
    ProbeFailed,
}

impl From<WorkerError> for D1OperationError {
    fn from(error: WorkerError) -> Self {
        Self::Provider(error)
    }
}

/// Executa INSERT ... ON CONFLICT + SELECT no mesmo batch D1.
/// Retornar Replay só se o hash corresponder, evitando replay de outro payload.
pub async fn claim(
    database: &D1Database,
    key: &IdempotencyKey,
    request_hash: &RequestHash,
) -> Result<commerce::ClaimResult, D1OperationError> {
    let claim = database.prepare(CLAIM_IDEMPOTENCY_SQL).bind_refs([
        &D1Type::Text(key.as_str()),
        &D1Type::Text(request_hash.as_str()),
    ])?;
    let lookup = database
        .prepare(LOAD_OPERATION_SQL)
        .bind_refs([&D1Type::Text(key.as_str())])?;
    let results = database.batch(vec![claim, lookup]).await?;
    let inserted = results
        .first()
        .and_then(|result| result.meta().ok().flatten())
        .and_then(|meta| meta.changes)
        .unwrap_or_default()
        > 0;
    if inserted {
        return Ok(commerce::ClaimResult::Claimed);
    }
    let row = results
        .get(1)
        .and_then(|result| result.results::<StoredOperation>().ok())
        .and_then(|rows| rows.into_iter().next())
        .ok_or(D1OperationError::InvalidRecord)?;
    if row.request_hash != request_hash.as_str() {
        return Ok(commerce::ClaimResult::Conflict);
    }
    Ok(commerce::ClaimResult::Replay(OperationRecord {
        request_hash: row.request_hash,
        state: parse_state(&row.state).ok_or(D1OperationError::InvalidRecord)?,
        response_json: row.response_json,
    }))
}

/// Completa apenas uma operação pendente cujo hash continua igual.
pub async fn complete(
    database: &D1Database,
    key: &IdempotencyKey,
    request_hash: &RequestHash,
    response_json: &str,
) -> Result<(), D1OperationError> {
    if response_json.len() > MAX_STORED_RESPONSE_BYTES {
        return Err(D1OperationError::ResponseTooLarge);
    }
    let statement = database.prepare(COMPLETE_OPERATION_SQL).bind_refs([
        &D1Type::Text(key.as_str()),
        &D1Type::Text(response_json),
        &D1Type::Text(request_hash.as_str()),
    ])?;
    let result = statement.first::<String>(Some("idempotency_key")).await?;
    result
        .map(|_| ())
        .ok_or(D1OperationError::TransitionConflict)
}

/// Marca falha sem permitir transições terminais ou interferência de outro payload.
pub async fn fail(
    database: &D1Database,
    key: &IdempotencyKey,
    request_hash: &RequestHash,
) -> Result<(), D1OperationError> {
    let statement = database.prepare(FAIL_OPERATION_SQL).bind_refs([
        &D1Type::Text(key.as_str()),
        &D1Type::Text(request_hash.as_str()),
    ])?;
    let result = statement.first::<String>(Some("idempotency_key")).await?;
    result
        .map(|_| ())
        .ok_or(D1OperationError::TransitionConflict)
}

#[derive(serde::Deserialize)]
struct StoredOperation {
    request_hash: String,
    state: String,
    response_json: Option<String>,
}

fn parse_state(value: &str) -> Option<OperationState> {
    match value {
        "pending" => Some(OperationState::Pending),
        "completed" => Some(OperationState::Completed),
        "failed" => Some(OperationState::Failed),
        _ => None,
    }
}

/// Exercita rollback atômico, replay e transições no D1 local do Wrangler.
pub async fn verify_local_storage(env: &worker::Env) -> Result<(), D1OperationError> {
    use sha2::{Digest, Sha256};
    use uuid::Uuid;

    let database = env.d1("DB").map_err(D1OperationError::Provider)?;
    let suffix = Uuid::new_v4().to_string();
    let rollback_key = IdempotencyKey::parse(format!("local-rollback-{suffix}"))
        .map_err(|_| D1OperationError::InvalidRecord)?;
    let operation_key = IdempotencyKey::parse(format!("local-operation-{suffix}"))
        .map_err(|_| D1OperationError::InvalidRecord)?;
    let failed_key = IdempotencyKey::parse(format!("local-failed-{suffix}"))
        .map_err(|_| D1OperationError::InvalidRecord)?;
    let hash_text = format!("{:x}", Sha256::digest(b"local d1 contract payload"));
    let request_hash =
        RequestHash::parse(hash_text).map_err(|_| D1OperationError::InvalidRecord)?;

    let claim_statement = database.prepare(CLAIM_IDEMPOTENCY_SQL).bind_refs([
        &D1Type::Text(rollback_key.as_str()),
        &D1Type::Text(request_hash.as_str()),
    ])?;
    let invalid_key = format!("local-invalid-{suffix}");
    let invalid = database.prepare(
        "INSERT INTO operation_records (idempotency_key, request_hash, state) VALUES (?1, ?2, 'invalid')",
    ).bind_refs([
        &D1Type::Text(&invalid_key),
        &D1Type::Text(request_hash.as_str()),
    ])?;
    if database.batch(vec![claim_statement, invalid]).await.is_ok() {
        return Err(D1OperationError::ProbeFailed);
    }
    let rollback_exists = database
        .prepare("SELECT idempotency_key FROM operation_records WHERE idempotency_key = ?1")
        .bind_refs([&D1Type::Text(rollback_key.as_str())])?
        .first::<String>(Some("idempotency_key"))
        .await?
        .is_some();
    if rollback_exists {
        return Err(D1OperationError::ProbeFailed);
    }

    if claim(&database, &operation_key, &request_hash).await? != commerce::ClaimResult::Claimed {
        return Err(D1OperationError::ProbeFailed);
    }
    if !matches!(
        claim(&database, &operation_key, &request_hash).await?,
        commerce::ClaimResult::Replay(OperationRecord {
            state: OperationState::Pending,
            ..
        })
    ) {
        return Err(D1OperationError::ProbeFailed);
    }
    let different_hash = RequestHash::parse(format!("{:x}", Sha256::digest(b"different payload")))
        .map_err(|_| D1OperationError::InvalidRecord)?;
    if claim(&database, &operation_key, &different_hash).await? != commerce::ClaimResult::Conflict {
        return Err(D1OperationError::ProbeFailed);
    }

    complete(&database, &operation_key, &request_hash, "{\"ok\":true}").await?;
    if complete(&database, &operation_key, &request_hash, "{\"ok\":true}")
        .await
        .is_ok()
    {
        return Err(D1OperationError::ProbeFailed);
    }
    if !matches!(
        claim(&database, &operation_key, &request_hash).await?,
        commerce::ClaimResult::Replay(OperationRecord {
            state: OperationState::Completed,
            response_json: Some(_),
            ..
        })
    ) {
        return Err(D1OperationError::ProbeFailed);
    }

    if claim(&database, &failed_key, &request_hash).await? != commerce::ClaimResult::Claimed {
        return Err(D1OperationError::ProbeFailed);
    }
    fail(&database, &failed_key, &request_hash).await?;
    if fail(&database, &failed_key, &request_hash).await.is_ok()
        || complete(&database, &failed_key, &request_hash, "{}")
            .await
            .is_ok()
    {
        return Err(D1OperationError::ProbeFailed);
    }

    for key in [&rollback_key, &operation_key, &failed_key] {
        database
            .prepare("DELETE FROM operation_records WHERE idempotency_key = ?1")
            .bind_refs([&D1Type::Text(key.as_str())])?
            .run()
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{OperationState, parse_state};

    #[test]
    fn persisted_states_are_explicit_and_unknown_states_are_rejected() {
        assert_eq!(parse_state("pending"), Some(OperationState::Pending));
        assert_eq!(parse_state("completed"), Some(OperationState::Completed));
        assert_eq!(parse_state("failed"), Some(OperationState::Failed));
        for invalid in ["", "Pending", "success", "unknown"] {
            assert_eq!(parse_state(invalid), None);
        }
    }
}
