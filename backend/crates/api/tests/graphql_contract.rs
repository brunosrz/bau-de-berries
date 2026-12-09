use api::build_schema;
use async_graphql::Request;

#[tokio::test]
async fn public_query_is_executable_and_has_no_internal_error_details() {
    let response = build_schema()
        .execute(Request::new("{ foundationStatus }"))
        .await;
    assert!(response.errors.is_empty());
    assert!(response.data.to_string().contains("Baú de Berries API"));
}

#[test]
fn schema_exposes_only_query_and_mutation_without_subscriptions() {
    let schema = build_schema().sdl();
    assert!(schema.contains("type Query"));
    assert!(schema.contains("type Mutation"));
    assert!(!schema.contains("subscription"));
}
