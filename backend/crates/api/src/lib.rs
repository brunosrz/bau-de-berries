//! Schema GraphQL e contratos públicos da API Rust.

use async_graphql::{EmptySubscription, Object, Schema};

pub type ApiSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn foundation_status(&self) -> &'static str {
        "Baú de Berries API"
    }
}

pub struct MutationRoot;

#[Object]
impl MutationRoot {
    async fn echo(&self, value: String) -> async_graphql::Result<String> {
        if value.len() > 256 {
            return Err(async_graphql::Error::new("valor acima do limite permitido"));
        }
        Ok(value)
    }

    async fn verify_local_bindings(
        &self,
        ctx: &async_graphql::Context<'_>,
    ) -> async_graphql::Result<LocalBindingProbe> {
        verify_local_bindings(ctx).await
    }
}

#[derive(async_graphql::SimpleObject)]
pub struct LocalBindingProbe {
    pub d1_migration: bool,
    pub r2_round_trip: bool,
}

pub fn build_schema() -> ApiSchema {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .limit_depth(8)
        .limit_complexity(100)
        .finish()
}

#[cfg(target_arch = "wasm32")]
async fn verify_local_bindings(
    ctx: &async_graphql::Context<'_>,
) -> async_graphql::Result<LocalBindingProbe> {
    use worker::{Data, Env};

    let env = ctx
        .data::<Env>()
        .map_err(|_| async_graphql::Error::new("verificação local indisponível"))?;
    let mode = env
        .var("APP_ENV")
        .map(|value| value.to_string())
        .unwrap_or_default();
    if mode != "local" {
        return Err(async_graphql::Error::new(
            "operação disponível somente no ambiente local",
        ));
    }

    let database = env
        .d1("DB")
        .map_err(|_| async_graphql::Error::new("D1 indisponível"))?;
    let migration_name = "operation_records";
    let query = database
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1")
        .bind_refs([&migration_name])
        .map_err(|_| async_graphql::Error::new("verificação D1 falhou"))?;
    let d1_migration = query
        .first::<String>(Some("name"))
        .await
        .map_err(|_| async_graphql::Error::new("verificação D1 falhou"))?
        .is_some();
    if !d1_migration {
        return Err(async_graphql::Error::new("migração D1 não aplicada"));
    }

    let bucket = env
        .bucket("OBJECTS")
        .map_err(|_| async_graphql::Error::new("R2 indisponível"))?;
    let key = format!("local-probes/{}", uuid::Uuid::new_v4());
    let payload = b"local binding probe".to_vec();
    bucket
        .put(&key, worker::Data::Bytes(payload.clone()))
        .execute()
        .await
        .map_err(|_| async_graphql::Error::new("gravação R2 falhou"))?;

    let object = bucket
        .get(&key)
        .execute()
        .await
        .map_err(|_| async_graphql::Error::new("leitura R2 falhou"))?
        .ok_or_else(|| async_graphql::Error::new("objeto R2 não encontrado"))?;
    let stored = object
        .bytes()
        .await
        .map_err(|_| async_graphql::Error::new("leitura R2 falhou"))?;
    bucket
        .delete(&key)
        .await
        .map_err(|_| async_graphql::Error::new("limpeza R2 falhou"))?;
    if stored != payload {
        return Err(async_graphql::Error::new("verificação R2 falhou"));
    }

    Ok(LocalBindingProbe {
        d1_migration,
        r2_round_trip: true,
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn verify_local_bindings(
    _ctx: &async_graphql::Context<'_>,
) -> async_graphql::Result<LocalBindingProbe> {
    Err(async_graphql::Error::new(
        "operação disponível somente no runtime local de Workers",
    ))
}

#[cfg(test)]
mod tests {
    use super::build_schema;
    use async_graphql::Request;

    #[tokio::test]
    async fn graph_ql_sample_query_and_mutation_are_executable() {
        let schema = build_schema();
        let query = schema.execute(Request::new("{ foundationStatus }")).await;
        assert!(query.errors.is_empty());
        assert_eq!(
            query.data.to_string(),
            "{\"foundationStatus\":\"Baú de Berries API\"}"
        );

        let mutation = schema
            .execute(Request::new("mutation { echo(value: \"teste\") }"))
            .await;
        assert!(mutation.errors.is_empty());
        assert_eq!(mutation.data.to_string(), "{\"echo\":\"teste\"}");
    }

    #[tokio::test]
    async fn mutation_rejects_values_over_the_contract_limit() {
        let schema = build_schema();
        let value = "x".repeat(257);
        let query = format!("mutation {{ echo(value: {value:?}) }}");
        let response = schema.execute(Request::new(query)).await;
        assert_eq!(response.errors.len(), 1);
        assert_eq!(
            response.errors[0].message,
            "valor acima do limite permitido"
        );
    }

    #[test]
    fn schema_matches_the_checked_in_frontend_contract() {
        assert_eq!(
            build_schema().sdl().trim(),
            include_str!("../../../schema.graphql").trim()
        );
    }
}
