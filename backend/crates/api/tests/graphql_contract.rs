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

#[test]
fn schema_export_command_matches_the_live_schema() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_export_schema"))
        .output()
        .expect("executar export_schema");
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        build_schema().sdl()
    );
}
