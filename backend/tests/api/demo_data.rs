use crate::support::canvas_builder::string_field;
use crate::support::constants::{
    ACTIVE_STATUS, DEMO_STATEMENT_NOT_ALLOWED_CODE, SUSPENDED_STATUS,
    TENANT_DEMO_DATA_TABLE_SET_ASIDE,
};
use crate::support::constants::{
    ADMIN_EMAIL, CONNECTION_RESOURCE, DEMO_CANVAS_NAME, DEMO_CELL_COUNT, DEMO_CONNECTION_NAME,
    DEMO_CONNECTION_NOT_CHANGEABLE_CODE, DEMO_CONNECTION_NOT_CHANGEABLE_MESSAGE,
    DEMO_DASHBOARD_CHART_COUNT, DEMO_DATA_DONE_STATUS, DEMO_DATA_PENDING_STATUS, DEMO_ORDER_COUNT,
    DEMO_ORDER_COUNT_QUERY, DEMO_SOURCE_TYPE, DEMO_SOURCE_TYPE_DISPLAY_NAME,
    DEMO_SUGGESTED_QUESTIONS, LIVE_AI_PROVIDER, MEMBER_ROLE, PLATFORM_MEMBER, PRIVATE_VISIBILITY,
    SUGGESTED_QUESTION_TABLE, SUGGESTED_QUESTION_TABLE_SET_ASIDE, TENANT_DEMO_DATA_TABLE,
    VIEWER_ACCESS,
};
use crate::support::conversation::answer_order_status_question;
use crate::support::database::{count_rows, insert_row, now, select_uuid, update_rows};
use crate::support::tenants::{add_member, create_tenant, create_user, sign_in};
use crate::support::test_app::JsonResponse;
use crate::support::{DeploymentFlags, TestApp, UserSession};
use reqwest::StatusCode;
use sea_orm::ConnectionTrait;
use serde_json::{Value, json};
use uuid::Uuid;

fn demo_data_for_new_tenants() -> DeploymentFlags {
    DeploymentFlags {
        is_demo_data_for_new_tenants_on: true,
        is_self_serve_tenant_creation_on: true,
        ..DeploymentFlags::default()
    }
}

async fn spawn_signed_in(deployment_flags: DeploymentFlags) -> TestApp {
    let app = TestApp::spawn_with_deployment_flags(deployment_flags).await;
    app.login_as_admin().await;
    app
}

async fn create_own_tenant(session: &UserSession, name: &str) -> Uuid {
    let created = session.post("/tenant", json!({ "name": name })).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    Uuid::parse_str(&string_field(&created.body, "id")).expect("the created tenant id")
}

async fn demo_connection(session: &UserSession) -> Value {
    let connections = session.get("/connection").await;
    assert_eq!(connections.status, StatusCode::OK, "{}", connections.body);
    let demo_connections: Vec<Value> = connections
        .body
        .as_array()
        .expect("connections")
        .iter()
        .filter(|connection| connection["source_type"] == DEMO_SOURCE_TYPE)
        .cloned()
        .collect();
    assert_eq!(demo_connections.len(), 1, "{}", connections.body);
    demo_connections[0].clone()
}

async fn execute_query(session: &UserSession, connection: &Value, query: &str) -> JsonResponse {
    session
        .post(
            &format!(
                "/connection/{}/execute-query",
                string_field(connection, "id")
            ),
            json!({ "query": query }),
        )
        .await
}

async fn assert_original_order_count(session: &UserSession, connection: &Value) {
    let counted = execute_query(session, connection, DEMO_ORDER_COUNT_QUERY).await;
    assert_eq!(counted.status, StatusCode::OK, "{}", counted.body);
    assert_eq!(
        counted.body["data"],
        json!([{ "order_count": DEMO_ORDER_COUNT }])
    );
}

async fn suggested_question_texts(session: &UserSession, connection: &Value) -> Vec<String> {
    let suggested = session
        .get(&format!(
            "/suggested_question/connection/{}",
            string_field(connection, "id")
        ))
        .await;
    assert_eq!(suggested.status, StatusCode::OK, "{}", suggested.body);
    let mut question_texts: Vec<String> = suggested
        .body
        .as_array()
        .expect("suggested questions")
        .iter()
        .map(|question| string_field(question, "question_text"))
        .collect();
    question_texts.sort();
    question_texts
}

fn sorted_demo_suggested_questions() -> Vec<String> {
    let mut question_texts: Vec<String> = DEMO_SUGGESTED_QUESTIONS
        .iter()
        .map(|question_text| question_text.to_string())
        .collect();
    question_texts.sort();
    question_texts
}

struct DemoRowCounts {
    demo_connections: i64,
    canvases: i64,
    cells: i64,
    suggested_questions: i64,
}

async fn demo_row_counts(app: &TestApp, tenant_id: Uuid) -> DemoRowCounts {
    DemoRowCounts {
        demo_connections: count_rows(
            app,
            "connection",
            &[
                ("tenant_id", tenant_id.into()),
                ("source_type", DEMO_SOURCE_TYPE.into()),
            ],
        )
        .await,
        canvases: count_rows(
            app,
            "canvas",
            &[
                ("tenant_id", tenant_id.into()),
                ("name", DEMO_CANVAS_NAME.into()),
            ],
        )
        .await,
        cells: count_rows(app, "cell", &[("tenant_id", tenant_id.into())]).await,
        suggested_questions: count_rows(
            app,
            SUGGESTED_QUESTION_TABLE,
            &[("tenant_id", tenant_id.into())],
        )
        .await,
    }
}

async fn assert_one_complete_demo(app: &TestApp, tenant_id: Uuid) {
    let row_counts = demo_row_counts(app, tenant_id).await;
    assert_eq!(row_counts.demo_connections, 1);
    assert_eq!(row_counts.canvases, 1);
    assert_eq!(row_counts.cells, DEMO_CELL_COUNT);
    assert_eq!(
        row_counts.suggested_questions,
        DEMO_SUGGESTED_QUESTIONS.len() as i64
    );
    assert_eq!(
        demo_data_records(app, tenant_id, DEMO_DATA_DONE_STATUS).await,
        1
    );
}

async fn demo_data_records(app: &TestApp, tenant_id: Uuid, status: &str) -> i64 {
    count_rows(
        app,
        TENANT_DEMO_DATA_TABLE,
        &[("tenant_id", tenant_id.into()), ("status", status.into())],
    )
    .await
}

async fn rename_table(app: &TestApp, current_name: &str, new_name: &str) {
    app.app_state
        .database_connection
        .execute_unprepared(&format!("ALTER TABLE {current_name} RENAME TO {new_name}"))
        .await
        .unwrap_or_else(|error| panic!("rename {current_name}: {error}"));
}

fn assert_demo_connection_not_changeable(refused: &JsonResponse) {
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    assert_eq!(
        refused.body["error_code"],
        DEMO_CONNECTION_NOT_CHANGEABLE_CODE
    );
    assert_eq!(
        refused.body["error"],
        DEMO_CONNECTION_NOT_CHANGEABLE_MESSAGE
    );
}

#[tokio::test]
async fn the_default_tenant_demo_is_a_demo_connection() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;

    let connections = app.get("/connection").await;
    assert_eq!(
        connections.body.as_array().expect("connections").len(),
        1,
        "{}",
        connections.body
    );
    let connection = demo_connection(&app).await;
    assert_eq!(connection["name"], DEMO_CONNECTION_NAME);
    assert_eq!(connection["status"], "ACTIVE");
    assert_eq!(
        connection["source_type_display_name"],
        DEMO_SOURCE_TYPE_DISPLAY_NAME
    );
    assert_eq!(connection["database"], DEMO_SOURCE_TYPE_DISPLAY_NAME);
    assert_eq!(connection["is_source_type_available"], true);
    assert_one_complete_demo(&app, app.tenant_id).await;
    assert_eq!(
        suggested_question_texts(&app, &connection).await,
        sorted_demo_suggested_questions()
    );
    assert_original_order_count(&app, &connection).await;
    assert!(app.fake_llm.received_requests().is_empty());
}

#[tokio::test]
async fn starting_again_does_not_seed_the_default_tenant_twice() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;

    app.restart_initialization().await;
    app.restart_initialization().await;

    assert_one_complete_demo(&app, app.tenant_id).await;
    assert_eq!(count_rows(&app, "connection", &[]).await, 1);
    assert_eq!(count_rows(&app, "canvas", &[]).await, 1);
}

#[tokio::test]
async fn the_default_tenant_demo_works_while_sqlite_is_disabled() {
    let app = spawn_signed_in(DeploymentFlags {
        disabled_connection_types: Some("SQLITE".to_string()),
        ..DeploymentFlags::default()
    })
    .await;

    let connection = demo_connection(&app).await;
    assert_eq!(connection["is_source_type_available"], true);
    assert_eq!(connection["status"], "ACTIVE");
    assert_original_order_count(&app, &connection).await;
}

#[tokio::test]
async fn the_demo_answers_a_question_while_sqlite_is_disabled() {
    let app = spawn_signed_in(DeploymentFlags {
        disabled_connection_types: Some("SQLITE".to_string()),
        ..DeploymentFlags::default()
    })
    .await;
    app.configure_live_ai_provider(LIVE_AI_PROVIDER).await;
    let connection = demo_connection(&app).await;

    answer_order_status_question(&app, &string_field(&connection, "id")).await;
}

#[tokio::test]
async fn the_demo_type_is_not_offered_for_new_connections() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;

    let offered = app.get("/connection/source_type").await;

    assert_eq!(offered.status, StatusCode::OK, "{}", offered.body);
    let offered_source_types: Vec<String> = offered
        .body
        .as_array()
        .expect("offered source types")
        .iter()
        .map(|offered_source_type| string_field(offered_source_type, "source_type"))
        .collect();
    assert_eq!(offered_source_types, ["POSTGRESQL", "SUPABASE", "SQLITE"]);
}

#[tokio::test]
async fn creating_a_demo_connection_through_the_api_is_refused() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;

    let refused = app
        .post(
            "/connection",
            json!({
                "name": "Another demo",
                "source_type": DEMO_SOURCE_TYPE,
                "database": "/etc/passwd",
                "port": null,
            }),
        )
        .await;

    assert_demo_connection_not_changeable(&refused);
    assert_eq!(count_rows(&app, "connection", &[]).await, 1);
}

#[tokio::test]
async fn editing_a_demo_connection_is_refused() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;
    let connection = demo_connection(&app).await;

    let refused = app
        .put(
            &format!("/connection/{}", string_field(&connection, "id")),
            json!({
                "name": "Renamed demo",
                "description": null,
                "database": "/etc/passwd",
                "host": null,
                "port": null,
                "schema": null,
                "username": null,
                "password": null,
            }),
        )
        .await;

    assert_demo_connection_not_changeable(&refused);
    let unchanged_connection = demo_connection(&app).await;
    assert_eq!(unchanged_connection["name"], DEMO_CONNECTION_NAME);
    assert_eq!(
        unchanged_connection["database"],
        DEMO_SOURCE_TYPE_DISPLAY_NAME
    );
    assert_original_order_count(&app, &unchanged_connection).await;
}

#[tokio::test]
async fn sharing_a_demo_connection_cannot_be_changed() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;
    let connection = demo_connection(&app).await;
    let connection_id = string_field(&connection, "id");
    let member = create_user(&app, "member", PLATFORM_MEMBER).await;
    add_member(&app, app.tenant_id, member.id, MEMBER_ROLE).await;

    let refused_visibility = app
        .put(
            &format!("/grant/{CONNECTION_RESOURCE}/{connection_id}/visibility"),
            json!({ "visibility": PRIVATE_VISIBILITY }),
        )
        .await;
    assert_demo_connection_not_changeable(&refused_visibility);

    let refused_grant = app
        .post(
            "/grant",
            json!({
                "resource_type": CONNECTION_RESOURCE,
                "resource_id": connection_id,
                "principal_user_id": member.id,
                "access_level": VIEWER_ACCESS,
            }),
        )
        .await;
    assert_demo_connection_not_changeable(&refused_grant);

    let member_session = sign_in(&app, &member).await.in_tenant(app.tenant_id);
    let seen_by_member = demo_connection(&member_session).await;
    assert_original_order_count(&member_session, &seen_by_member).await;
}

#[tokio::test]
async fn a_demo_connection_reports_that_it_cannot_be_edited_shared_or_deleted() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;

    let listed_connection = demo_connection(&app).await;
    let read_connection = app
        .get(&format!(
            "/connection/{}",
            string_field(&listed_connection, "id")
        ))
        .await;

    let no_capabilities = json!({ "can_edit": false, "can_delete": false, "can_share": false });
    assert_eq!(listed_connection["capabilities"], no_capabilities);
    assert_eq!(read_connection.body["capabilities"], no_capabilities);
}

#[tokio::test]
async fn a_self_serve_tenant_and_an_administrator_tenant_each_get_the_demo_without_a_model_call() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    let member = create_user(&app, "member", PLATFORM_MEMBER).await;
    let member_session = sign_in(&app, &member).await;

    let self_serve_tenant_id = create_own_tenant(&member_session, "Self serve").await;
    let administrator_tenant_id = create_own_tenant(&app, "By the administrator").await;

    for (tenant_id, owner_session) in [
        (
            self_serve_tenant_id,
            member_session.in_tenant(self_serve_tenant_id),
        ),
        (
            administrator_tenant_id,
            app.in_tenant(administrator_tenant_id),
        ),
    ] {
        assert_one_complete_demo(&app, tenant_id).await;
        let connection = demo_connection(&owner_session).await;
        assert_eq!(connection["status"], "ACTIVE");
        assert_eq!(
            suggested_question_texts(&owner_session, &connection).await,
            sorted_demo_suggested_questions()
        );
        assert_original_order_count(&owner_session, &connection).await;
        let canvas_id = select_uuid(&app, "canvas", "id", &[("tenant_id", tenant_id.into())]).await;
        let dashboard = owner_session
            .get(&format!("/dashboard/canvas/{canvas_id}"))
            .await;
        assert_eq!(dashboard.status, StatusCode::OK, "{}", dashboard.body);
        assert_eq!(
            dashboard.body["layout"].as_array().expect("layout").len(),
            DEMO_DASHBOARD_CHART_COUNT
        );
    }
    assert_eq!(
        count_rows(
            &app,
            "canvas",
            &[
                ("tenant_id", self_serve_tenant_id.into()),
                ("owner_user_id", member.id.into()),
            ],
        )
        .await,
        1,
        "the demo canvas belongs to the person who created the tenant"
    );
    assert!(app.fake_llm.received_requests().is_empty());
}

#[tokio::test]
async fn a_new_tenant_gets_nothing_while_the_flag_is_off() {
    let app = spawn_signed_in(DeploymentFlags {
        is_self_serve_tenant_creation_on: true,
        ..DeploymentFlags::default()
    })
    .await;
    let member = create_user(&app, "member", PLATFORM_MEMBER).await;
    let member_session = sign_in(&app, &member).await;

    let tenant_id = create_own_tenant(&member_session, "No demo").await;

    let row_counts = demo_row_counts(&app, tenant_id).await;
    assert_eq!(row_counts.demo_connections, 0);
    assert_eq!(row_counts.canvases, 0);
    assert_eq!(row_counts.cells, 0);
    assert_eq!(row_counts.suggested_questions, 0);
    assert_eq!(
        count_rows(
            &app,
            TENANT_DEMO_DATA_TABLE,
            &[("tenant_id", tenant_id.into())]
        )
        .await,
        0
    );
}

#[tokio::test]
async fn a_statement_that_changes_demo_data_fails_and_another_tenant_sees_the_original() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    let other_tenant_id = create_own_tenant(&app, "Another tenant").await;
    let other_tenant_session = app.in_tenant(other_tenant_id);
    let connection = demo_connection(&app).await;
    let other_tenant_connection = demo_connection(&other_tenant_session).await;

    for changing_statement in [
        "UPDATE orders SET order_status = 'tampered'",
        "DELETE FROM orders",
        "DROP TABLE orders",
        "CREATE TABLE intruder (id INTEGER)",
    ] {
        let refused = execute_query(&app, &connection, changing_statement).await;
        assert_ne!(
            refused.status,
            StatusCode::OK,
            "{changing_statement}: {}",
            refused.body
        );
    }
    for _session in 0..8 {
        execute_query(
            &app,
            &connection,
            "CREATE TEMP VIEW orders AS SELECT 1 AS order_id",
        )
        .await;
    }

    for _session in 0..8 {
        assert_original_order_count(&other_tenant_session, &other_tenant_connection).await;
    }
    assert_original_order_count(&app, &connection).await;
}

#[tokio::test]
async fn demo_statements_that_reach_other_files_are_refused() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;
    let connection = demo_connection(&app).await;
    let copied_database_path = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));

    for refused_statement in [
        format!("VACUUM INTO '{}'", copied_database_path.display()),
        format!(
            "select 1; ATTACH DATABASE '{}' AS other",
            copied_database_path.display()
        ),
        "PRAGMA database_list".to_string(),
    ] {
        let refused = execute_query(&app, &connection, &refused_statement).await;
        assert_eq!(
            refused.status,
            StatusCode::FORBIDDEN,
            "{refused_statement}: {}",
            refused.body
        );
        assert_eq!(refused.body["error_code"], DEMO_STATEMENT_NOT_ALLOWED_CODE);
    }

    assert!(!copied_database_path.exists());
    assert_original_order_count(&app, &connection).await;
}

#[tokio::test]
async fn a_retry_does_nothing_while_the_flag_is_off() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;
    let tenant_id = create_tenant(&app, "Left pending").await;
    let owner_user_id = select_uuid(&app, "user", "id", &[("email", ADMIN_EMAIL.into())]).await;
    insert_row(
        &app,
        TENANT_DEMO_DATA_TABLE,
        &[
            ("tenant_id", tenant_id.into()),
            ("owner_user_id", owner_user_id.into()),
            ("status", DEMO_DATA_PENDING_STATUS.into()),
            ("created_at", now().into()),
            ("updated_at", now().into()),
        ],
    )
    .await;

    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_eq!(
        demo_data_records(&app, tenant_id, DEMO_DATA_PENDING_STATUS).await,
        1
    );
    assert_eq!(demo_row_counts(&app, tenant_id).await.demo_connections, 0);
}

#[tokio::test]
async fn a_retry_leaves_a_tenant_that_another_run_is_seeding() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    let tenant_id = create_tenant(&app, "Being seeded").await;
    let owner_user_id = select_uuid(&app, "user", "id", &[("email", ADMIN_EMAIL.into())]).await;
    insert_row(
        &app,
        TENANT_DEMO_DATA_TABLE,
        &[
            ("tenant_id", tenant_id.into()),
            ("owner_user_id", owner_user_id.into()),
            ("status", DEMO_DATA_PENDING_STATUS.into()),
            ("claimed_at", now().into()),
            ("created_at", now().into()),
            ("updated_at", now().into()),
        ],
    )
    .await;

    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_eq!(
        demo_data_records(&app, tenant_id, DEMO_DATA_PENDING_STATUS).await,
        1
    );
    assert_eq!(demo_row_counts(&app, tenant_id).await.demo_connections, 0);

    update_rows(
        &app,
        TENANT_DEMO_DATA_TABLE,
        &[("claimed_at", (now() - chrono::Duration::hours(1)).into())],
        &[("tenant_id", tenant_id.into())],
    )
    .await;
    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_one_complete_demo(&app, tenant_id).await;
}

#[tokio::test]
async fn seeding_that_fails_is_retried_until_one_demo_exists() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    rename_table(
        &app,
        SUGGESTED_QUESTION_TABLE,
        SUGGESTED_QUESTION_TABLE_SET_ASIDE,
    )
    .await;

    let tenant_id = create_own_tenant(&app, "Seeded later").await;

    assert_eq!(
        demo_data_records(&app, tenant_id, DEMO_DATA_PENDING_STATUS).await,
        1
    );
    let memberships = app.get("/tenant").await;
    assert!(
        memberships
            .body
            .as_array()
            .expect("memberships")
            .iter()
            .any(|membership| membership["tenant_id"] == tenant_id.to_string()),
        "the tenant is created even though its demo failed: {}",
        memberships.body
    );

    sopho::retry_pending_demo_data(&app.app_state).await;
    assert_eq!(
        demo_data_records(&app, tenant_id, DEMO_DATA_PENDING_STATUS).await,
        1
    );

    rename_table(
        &app,
        SUGGESTED_QUESTION_TABLE_SET_ASIDE,
        SUGGESTED_QUESTION_TABLE,
    )
    .await;
    let partial_row_counts = demo_row_counts(&app, tenant_id).await;
    assert_eq!(partial_row_counts.demo_connections, 1);
    assert_eq!(partial_row_counts.canvases, 0);
    assert_eq!(partial_row_counts.suggested_questions, 0);

    for _retry in 0..3 {
        sopho::retry_pending_demo_data(&app.app_state).await;
        assert_one_complete_demo(&app, tenant_id).await;
    }
    assert_one_complete_demo(&app, app.tenant_id).await;
}

#[tokio::test]
async fn a_retry_seeds_even_when_the_recorded_canvas_was_deleted() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    let tenant_id = create_tenant(&app, "Half seeded").await;
    let owner_user_id = select_uuid(&app, "user", "id", &[("email", ADMIN_EMAIL.into())]).await;
    insert_row(
        &app,
        TENANT_DEMO_DATA_TABLE,
        &[
            ("tenant_id", tenant_id.into()),
            ("owner_user_id", owner_user_id.into()),
            ("status", DEMO_DATA_PENDING_STATUS.into()),
            ("canvas_id", Uuid::new_v4().into()),
            ("created_at", now().into()),
            ("updated_at", now().into()),
        ],
    )
    .await;

    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_one_complete_demo(&app, tenant_id).await;
}

#[tokio::test]
async fn a_retry_replaces_the_canvas_it_recorded_instead_of_adding_a_second() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    let tenant_id = create_own_tenant(&app, "Seeded twice").await;
    let first_canvas_id =
        select_uuid(&app, "canvas", "id", &[("tenant_id", tenant_id.into())]).await;
    let reopened_records = update_rows(
        &app,
        TENANT_DEMO_DATA_TABLE,
        &[
            ("status", DEMO_DATA_PENDING_STATUS.into()),
            (
                "claimed_at",
                Option::<chrono::DateTime<chrono::FixedOffset>>::None.into(),
            ),
        ],
        &[("tenant_id", tenant_id.into())],
    )
    .await;
    assert_eq!(reopened_records, 1);

    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_one_complete_demo(&app, tenant_id).await;
    let second_canvas_id =
        select_uuid(&app, "canvas", "id", &[("tenant_id", tenant_id.into())]).await;
    assert_ne!(first_canvas_id, second_canvas_id);
}

#[tokio::test]
async fn a_tenant_is_not_created_when_its_demo_cannot_be_recorded() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    rename_table(
        &app,
        TENANT_DEMO_DATA_TABLE,
        TENANT_DEMO_DATA_TABLE_SET_ASIDE,
    )
    .await;

    let refused = app
        .post("/tenant", json!({ "name": "Never recorded" }))
        .await;

    rename_table(
        &app,
        TENANT_DEMO_DATA_TABLE_SET_ASIDE,
        TENANT_DEMO_DATA_TABLE,
    )
    .await;
    assert_eq!(
        refused.status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "{}",
        refused.body
    );
    assert_eq!(
        count_rows(&app, "tenant", &[("name", "Never recorded".into())]).await,
        0
    );
}

#[tokio::test]
async fn a_retry_leaves_a_suspended_tenant_until_it_is_active_again() {
    let app = spawn_signed_in(demo_data_for_new_tenants()).await;
    let tenant_id = create_tenant(&app, "Suspended").await;
    let owner_user_id = select_uuid(&app, "user", "id", &[("email", ADMIN_EMAIL.into())]).await;
    insert_row(
        &app,
        TENANT_DEMO_DATA_TABLE,
        &[
            ("tenant_id", tenant_id.into()),
            ("owner_user_id", owner_user_id.into()),
            ("status", DEMO_DATA_PENDING_STATUS.into()),
            ("created_at", now().into()),
            ("updated_at", now().into()),
        ],
    )
    .await;
    update_rows(
        &app,
        "tenant",
        &[("status", SUSPENDED_STATUS.into())],
        &[("id", tenant_id.into())],
    )
    .await;

    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_eq!(
        demo_data_records(&app, tenant_id, DEMO_DATA_PENDING_STATUS).await,
        1
    );
    assert_eq!(demo_row_counts(&app, tenant_id).await.demo_connections, 0);

    update_rows(
        &app,
        "tenant",
        &[("status", ACTIVE_STATUS.into())],
        &[("id", tenant_id.into())],
    )
    .await;
    sopho::retry_pending_demo_data(&app.app_state).await;

    assert_one_complete_demo(&app, tenant_id).await;
}

#[tokio::test]
async fn the_refresh_leaves_demo_questions_unchanged() {
    let app = spawn_signed_in(DeploymentFlags::default()).await;
    app.configure_live_ai_provider(LIVE_AI_PROVIDER).await;
    let connection = demo_connection(&app).await;
    let aged_rows = update_rows(
        &app,
        SUGGESTED_QUESTION_TABLE,
        &[("generated_at", (now() - chrono::Duration::days(3)).into())],
        &[("tenant_id", app.tenant_id.into())],
    )
    .await;
    assert_eq!(aged_rows, DEMO_SUGGESTED_QUESTIONS.len() as u64);
    let llm_requests_before_refresh = app.fake_llm.received_requests().len();

    sopho::refresh_stale_suggested_questions(&app.app_state).await;

    assert_eq!(
        app.fake_llm.received_requests().len(),
        llm_requests_before_refresh
    );
    assert_eq!(
        suggested_question_texts(&app, &connection).await,
        sorted_demo_suggested_questions()
    );
}

#[tokio::test]
async fn the_retry_job_is_scheduled_only_with_the_flag_on() {
    let without_the_flag = TestApp::spawn_with_deployment_flags(DeploymentFlags {
        is_background_suggested_question_refresh_off: true,
        ..DeploymentFlags::default()
    })
    .await;
    assert!(
        !sopho::is_any_background_job_scheduled(&without_the_flag.app_state)
            .await
            .expect("build the scheduler")
    );

    let with_the_flag = TestApp::spawn_with_deployment_flags(DeploymentFlags {
        is_background_suggested_question_refresh_off: true,
        is_demo_data_for_new_tenants_on: true,
        ..DeploymentFlags::default()
    })
    .await;
    assert!(
        sopho::is_any_background_job_scheduled(&with_the_flag.app_state)
            .await
            .expect("build the scheduler")
    );
}
