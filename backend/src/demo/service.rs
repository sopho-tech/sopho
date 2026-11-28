use std::collections::{HashMap, HashSet};

use sea_orm::TransactionTrait;
use tracing::{Instrument, error, info};
use uuid::Uuid;

use crate::authorization::constants::Visibility;
use crate::authorization::dto::{Actor, ResourceOwnership, TenantId};
use crate::canvas::dto::CreateCanvasDto;
use crate::canvas::service as canvas_service;
use crate::cell::dto::CreateCellDto;
use crate::cell::service::execute_create_cell;
use crate::common::AppState;
use crate::common::time_utils;
use crate::connection::service as connection_service;
use crate::dashboard::service::{execute_update_dashboard, get_dashboard_by_canvas_id_entity};
use crate::dashboard::{DashboardDto, Layout};
use crate::demo::constants::{
    DEMO_CANVAS_DESCRIPTION, DEMO_CANVAS_NAME, DEMO_DATA_CLAIM_STALE_AFTER_MINUTES,
    DEMO_SUGGESTED_QUESTIONS, DemoDataStatus,
};
use crate::demo::repository;
use crate::entity::tenant_demo_data;
use crate::feature_flag::constants::FeatureFlag;
use crate::feature_flag::service as feature_flag_service;
use crate::request_trace::constants::DEMO_DATA_RETRY_JOB;
use crate::request_trace::service as request_trace_service;
use crate::suggested_question::service as suggested_question_service;
use crate::tenant::service as tenant_service;

pub async fn ensure_demo_data_for_default_tenant(
    app_state: &AppState,
    default_tenant_id: Uuid,
    owner_user_id: Uuid,
) -> anyhow::Result<()> {
    let database_connection = &app_state.database_connection;
    let tenant_demo_data = match repository::find_tenant_demo_data(
        database_connection,
        default_tenant_id,
    )
    .await?
    {
        Some(existing_tenant_demo_data) => {
            if existing_tenant_demo_data.status == DemoDataStatus::Done.as_str() {
                return Ok(());
            }
            repository::claim_pending_tenant_demo_data(
                database_connection,
                default_tenant_id,
                None,
            )
            .await?;
            repository::find_tenant_demo_data(database_connection, default_tenant_id)
                    .await?
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "Tenant {default_tenant_id} lost its demo data record while it was being claimed"
                        )
                    })?
        }
        None => {
            repository::insert_pending_tenant_demo_data(
                database_connection,
                default_tenant_id,
                owner_user_id,
            )
            .await?
        }
    };
    seed_claimed_demo_data(app_state, tenant_demo_data).await
}

pub async fn record_pending_demo_data_transaction(
    transaction: &sea_orm::DatabaseTransaction,
    tenant_id: Uuid,
    owner_user_id: Uuid,
) -> Result<(), sea_orm::DbErr> {
    repository::insert_pending_tenant_demo_data(transaction, tenant_id, owner_user_id).await?;
    Ok(())
}

pub async fn seed_demo_data_for_new_tenant(app_state: &AppState, tenant_id: Uuid) {
    let tenant_demo_data = match repository::find_tenant_demo_data(
        &app_state.database_connection,
        tenant_id,
    )
    .await
    {
        Ok(Some(pending_tenant_demo_data)) => pending_tenant_demo_data,
        Ok(None) => {
            error!("Tenant {tenant_id} was created without a demo data record");
            return;
        }
        Err(database_error) => {
            error!(
                "Demo data record could not be read for tenant {tenant_id}; the retry job will try again: {database_error}"
            );
            return;
        }
    };
    if let Err(seeding_error) = seed_claimed_demo_data(app_state, tenant_demo_data).await {
        error!(
            "Demo data seeding failed for tenant {tenant_id}; the retry job will try again: {seeding_error:#}"
        );
    }
}

pub fn is_demo_data_for_new_tenants_enabled(app_state: &AppState) -> bool {
    feature_flag_service::is_feature_enabled(app_state, FeatureFlag::DemoDataForNewTenants)
}

pub async fn retry_pending_demo_data(app_state: &AppState) {
    if !is_demo_data_for_new_tenants_enabled(app_state) {
        return;
    }
    let pending_tenant_demo_data =
        match repository::list_pending_tenant_demo_data(&app_state.database_connection).await {
            Ok(pending_tenant_demo_data) => pending_tenant_demo_data,
            Err(database_error) => {
                error!("Demo data retry could not list the pending tenants: {database_error}");
                return;
            }
        };
    let active_tenant_ids: HashSet<Uuid> =
        match tenant_service::list_active_tenant_ids(app_state).await {
            Ok(active_tenant_ids) => active_tenant_ids.into_iter().collect(),
            Err(listing_error) => {
                error!("Demo data retry could not list the active tenants: {listing_error}");
                return;
            }
        };
    for tenant_demo_data in pending_tenant_demo_data {
        let tenant_id = tenant_demo_data.tenant_id;
        if !active_tenant_ids.contains(&tenant_id) {
            info!("Demo data retry skipped tenant {tenant_id} because it is not active");
            continue;
        }
        let job_span =
            request_trace_service::background_job_span_for_tenant(DEMO_DATA_RETRY_JOB, tenant_id);
        async {
            match claim_and_seed_pending_demo_data(app_state, tenant_id).await {
                Ok(true) => info!("Demo data retry seeded tenant {tenant_id}"),
                Ok(false) => {
                    info!("Demo data retry left tenant {tenant_id} to the run that is seeding it")
                }
                Err(seeding_error) => {
                    error!("Demo data retry failed for tenant {tenant_id}: {seeding_error:#}")
                }
            }
        }
        .instrument(job_span)
        .await;
    }
}

async fn claim_and_seed_pending_demo_data(
    app_state: &AppState,
    tenant_id: Uuid,
) -> anyhow::Result<bool> {
    let claims_older_than =
        time_utils::now_utc() - chrono::Duration::minutes(DEMO_DATA_CLAIM_STALE_AFTER_MINUTES);
    let claimed_rows = repository::claim_pending_tenant_demo_data(
        &app_state.database_connection,
        tenant_id,
        Some(claims_older_than.into()),
    )
    .await?;
    if claimed_rows != 1 {
        return Ok(false);
    }
    let tenant_demo_data =
        repository::find_tenant_demo_data(&app_state.database_connection, tenant_id)
            .await?
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Tenant {tenant_id} lost its demo data record while it was being claimed"
                )
            })?;
    seed_claimed_demo_data(app_state, tenant_demo_data).await?;
    Ok(true)
}

async fn seed_claimed_demo_data(
    app_state: &AppState,
    tenant_demo_data: tenant_demo_data::Model,
) -> anyhow::Result<()> {
    let tenant_id = tenant_demo_data.tenant_id;
    let seeding_result = seed_pending_demo_data(app_state, tenant_demo_data).await;
    if seeding_result.is_err() {
        repository::release_tenant_demo_data_claim(&app_state.database_connection, tenant_id)
            .await?;
    }
    seeding_result
}

async fn seed_pending_demo_data(
    app_state: &AppState,
    tenant_demo_data: tenant_demo_data::Model,
) -> anyhow::Result<()> {
    let demo_data_status = <DemoDataStatus as std::str::FromStr>::from_str(
        &tenant_demo_data.status,
    )
    .map_err(|_| {
        anyhow::anyhow!(
            "Tenant {} has an unknown demo data status {:?}",
            tenant_demo_data.tenant_id,
            tenant_demo_data.status
        )
    })?;
    match demo_data_status {
        DemoDataStatus::Done => return Ok(()),
        DemoDataStatus::Pending => {}
    }

    let owner_user_id = tenant_demo_data.owner_user_id;
    let tenant_id = TenantId::from_system_unchecked(tenant_demo_data.tenant_id);
    let tenant_id = &tenant_id;
    let system_actor = Actor::system();

    let connection = connection_service::find_or_create_demo_connection(
        app_state,
        tenant_id,
        owner_user_id,
        &system_actor,
    )
    .await
    .map_err(|creation_error| {
        anyhow::anyhow!("Failed to create connection when seeding demo data: {creation_error}")
    })?;

    suggested_question_service::replace_with_fixed_questions(
        app_state,
        tenant_id,
        connection.id,
        DEMO_SUGGESTED_QUESTIONS
            .iter()
            .map(|question_text| question_text.to_string())
            .collect(),
        &system_actor,
    )
    .await
    .map_err(|database_error| {
        anyhow::anyhow!(
            "Failed to store the suggested questions when seeding demo data: {database_error}"
        )
    })?;

    if let Some(partially_seeded_canvas_id) = tenant_demo_data.canvas_id {
        canvas_service::execute_delete_canvas_if_present(
            app_state,
            tenant_id,
            partially_seeded_canvas_id,
        )
        .await
        .map_err(|deletion_error| {
            anyhow::anyhow!(
                "Failed to clear the partially seeded canvas when seeding demo data: {deletion_error}"
            )
        })?;
    }

    let canvas_transaction = app_state.database_connection.begin().await?;
    let canvas_result = canvas_service::execute_create_canvas_transaction(
        &canvas_transaction,
        tenant_id,
        ResourceOwnership {
            owner_user_id,
            visibility: Visibility::Tenant,
        },
        &system_actor,
        CreateCanvasDto {
            name: DEMO_CANVAS_NAME.to_string(),
            description: Some(DEMO_CANVAS_DESCRIPTION.to_string()),
        },
    )
    .await
    .map_err(|creation_error| {
        anyhow::anyhow!("Failed to create canvas when seeding demo data: {creation_error}")
    })?;
    let recorded_rows = repository::record_seeded_canvas(
        &canvas_transaction,
        tenant_id.get_uuid(),
        canvas_result.canvas.id,
    )
    .await?;
    if recorded_rows != 1 {
        anyhow::bail!(
            "Tenant {} has no demo data record to store its canvas on",
            tenant_id.get_uuid()
        );
    }
    canvas_transaction.commit().await?;

    let connection_id = connection.id;
    let notebook_id = canvas_result.notebook.id;

    let sql_cells: Vec<(i32, &'static str, &'static str)> = vec![
        (
            0,
            "Avg Review Score",
            "select AVG(review_score) from order_reviews",
        ),
        (
            2,
            "Total GMV",
            "select sum(oi.price + oi.freight_value) from order_items oi inner join orders o on oi.order_id = o.order_id",
        ),
        (
            4,
            "On-Time Delivery Rate",
            "SELECT CAST(SUM(CASE WHEN order_delivered_customer_date <= order_estimated_delivery_date THEN 1 ELSE 0 END) AS FLOAT) * 100 / COUNT(1) as on_time_delivery_percentage FROM orders WHERE order_delivered_customer_date IS NOT NULL",
        ),
        (
            7,
            "Monthly Revenue",
            "select SUM(op.payment_value) as revenue, strftime('%Y-%m', o.order_purchase_timestamp) as order_month from orders o inner join order_payments op on o.order_id = op.order_id group by order_month order by order_month asc",
        ),
        (
            9,
            "Orders by Status",
            "select count(1) as order_count, order_status from orders group by order_status",
        ),
        (
            11,
            "Avg Order Value",
            "select ROUND(AVG(op.payment_value),2) as avg_order_value, strftime('%Y-%m', o.order_purchase_timestamp) as order_month from orders o inner join order_payments op on o.order_id = op.order_id group by order_month",
        ),
        (
            13,
            "Top Products",
            "select p.product_id, SUM(oi.price) as total_revenue from order_items oi inner join products p on oi.product_id = p.product_id group by p.product_id order by total_revenue desc limit 10",
        ),
        (
            15,
            "Top Sellers GMV",
            "select seller_id, SUM(price) as gmv from order_items group by seller_id order by gmv desc limit 10",
        ),
        (
            17,
            "Revenue by Payment Type",
            "select payment_type, SUM(payment_value) as total_payment_value from order_payments group by payment_type",
        ),
        (
            19,
            "Review Score Distribution",
            "select review_score, count(1) as number_of_reviews from order_reviews group by review_score",
        ),
        (
            21,
            "Review Score Trend With Time",
            "select ROUND(AVG(review_score), 2) as avg_review_score, strftime('%Y-%m', review_creation_date) as review_month from order_reviews group by review_month",
        ),
        (23, "Order Reviews", "select * from order_reviews"),
    ];

    let mut sql_id_map: HashMap<u8, Uuid> = HashMap::new();
    let mut chart_id_map: HashMap<u8, Uuid> = HashMap::new();

    for (idx, (display_order, name, content)) in sql_cells.into_iter().enumerate() {
        match execute_create_cell(
            app_state,
            tenant_id,
            CreateCellDto {
                notebook_id,
                connection_id: Some(connection_id),
                name: Some(name.to_string()),
                content: Some(content.to_string()),
                display_order: Some(display_order),
                cell_type: crate::cell::constants::CellType::Sql,
            },
            &system_actor,
        )
        .await
        {
            Ok(cell) => {
                sql_id_map.insert(idx as u8, cell.id);
            }
            Err(e) => {
                return Err(anyhow::anyhow!(
                    "Failed to create SQL cell when seeding demo data: {}",
                    e
                ));
            }
        }
    }

    let chart_cells_data: Vec<(u8, i32, &'static str, &'static str)> = vec![
        (
            0,
            1,
            "Avg Review Score",
            r#"{"chart_type":"METRIC","cell_id":"PLACEHOLDER","decimal_precision":2,"format":"DEFAULT"}"#,
        ),
        (
            1,
            3,
            "Total GMV",
            r#"{"chart_type":"METRIC","cell_id":"PLACEHOLDER","decimal_precision":2,"format":"CURRENCY"}"#,
        ),
        (
            2,
            5,
            "On-Time Delivery Rate",
            r#"{"chart_type":"METRIC","cell_id":"PLACEHOLDER","decimal_precision":2,"format":"PERCENTAGE"}"#,
        ),
        (
            3,
            8,
            "Monthly Revenue",
            r#"{"x_axis":"order_month","x_axis_alias":"order_month","series":[{"column":"revenue","aggregate_function":"MAX","label":null,"alias":"revenue"}],"y_axis_sort_by":"revenue","bar_layout":"GROUPED","chart_type":"LINE","cell_id":"PLACEHOLDER","orientation":"HORIZONTAL","y_axis_sort_order":"NONE","x_axis_tick_show":"SHOW","y_axis_tick_show":"SHOW","axis_minor_tick_show":"SHOW","show_dots":"SHOW"}"#,
        ),
        (
            4,
            10,
            "Orders by Status",
            r#"{"chart_type":"PIE","cell_id":"PLACEHOLDER","category":"order_status","value":"order_count","aggregate_function":"MAX"}"#,
        ),
        (
            5,
            12,
            "Avg Order Value",
            r#"{"x_axis":"order_month","x_axis_alias":"order_month","series":[{"column":"avg_order_value","aggregate_function":"MAX","label":null,"alias":"avg_order_value"}],"y_axis_sort_by":"avg_order_value","bar_layout":"GROUPED","chart_type":"LINE","cell_id":"PLACEHOLDER","orientation":"HORIZONTAL","y_axis_sort_order":"NONE","x_axis_tick_show":"SHOW","y_axis_tick_show":"SHOW","axis_minor_tick_show":"SHOW","show_dots":"SHOW"}"#,
        ),
        (
            6,
            14,
            "Top Products",
            r#"{"x_axis":"product_id","x_axis_alias":"product_id","series":[{"column":"total_revenue","aggregate_function":"MAX","label":null,"alias":"total_revenue"}],"y_axis_sort_by":"total_revenue","bar_layout":"GROUPED","chart_type":"BAR","cell_id":"PLACEHOLDER","orientation":"HORIZONTAL","y_axis_sort_order":"DESC","x_axis_tick_show":"HIDE","y_axis_tick_show":"SHOW","axis_minor_tick_show":"SHOW"}"#,
        ),
        (
            7,
            16,
            "Top Sellers GMV",
            r#"{"x_axis":"seller_id","x_axis_alias":"seller_id","series":[{"column":"gmv","aggregate_function":"MAX","label":null,"alias":"gmv"}],"y_axis_sort_by":"gmv","bar_layout":"GROUPED","chart_type":"BAR","cell_id":"PLACEHOLDER","orientation":"HORIZONTAL","y_axis_sort_order":"DESC","x_axis_tick_show":"HIDE","y_axis_tick_show":"SHOW","axis_minor_tick_show":"SHOW"}"#,
        ),
        (
            8,
            18,
            "Revenue by Payment Type",
            r#"{"chart_type":"PIE","cell_id":"PLACEHOLDER","category":"payment_type","value":"total_payment_value","aggregate_function":"MAX"}"#,
        ),
        (
            9,
            20,
            "Review Score Distribution",
            r#"{"x_axis":"review_score","x_axis_alias":"review_score","series":[{"column":"number_of_reviews","aggregate_function":"MAX","label":null,"alias":"number_of_reviews"}],"y_axis_sort_by":"number_of_reviews","bar_layout":"GROUPED","chart_type":"BAR","cell_id":"PLACEHOLDER","orientation":"HORIZONTAL","y_axis_sort_order":"DESC","x_axis_tick_show":"SHOW","y_axis_tick_show":"SHOW","axis_minor_tick_show":"SHOW"}"#,
        ),
        (
            10,
            22,
            "Review Score Trend With Time",
            r#"{"x_axis":"review_month","x_axis_alias":"review_month","series":[{"column":"avg_review_score","aggregate_function":"MAX","label":null,"alias":"avg_review_score"}],"y_axis_sort_by":"avg_review_score","bar_layout":"GROUPED","chart_type":"LINE","cell_id":"PLACEHOLDER","orientation":"HORIZONTAL","y_axis_sort_order":"NONE","x_axis_tick_show":"SHOW","y_axis_tick_show":"SHOW","axis_minor_tick_show":"SHOW","show_dots":"SHOW"}"#,
        ),
    ];

    for (chart_idx, (sql_idx, display_order, name, content_template)) in
        chart_cells_data.into_iter().enumerate()
    {
        let source_cell_id = sql_id_map
            .get(&sql_idx)
            .copied()
            .unwrap_or_else(Uuid::new_v4);
        let content =
            content_template.replace("\"PLACEHOLDER\"", &format!("\"{}\"", source_cell_id));
        match execute_create_cell(
            app_state,
            tenant_id,
            CreateCellDto {
                notebook_id,
                connection_id: None,
                name: Some(name.to_string()),
                content: Some(content),
                display_order: Some(display_order),
                cell_type: crate::cell::constants::CellType::Chart,
            },
            &system_actor,
        )
        .await
        {
            Ok(cell) => {
                chart_id_map.insert(chart_idx as u8, cell.id);
            }
            Err(e) => {
                return Err(anyhow::anyhow!(
                    "Failed to create chart cell when seeding demo data: {}",
                    e
                ));
            }
        }
    }

    let canvas_id = canvas_result.canvas.id;
    let dashboard = match get_dashboard_by_canvas_id_entity(app_state, tenant_id, canvas_id).await {
        Ok(d) => d,
        Err(e) => {
            return Err(anyhow::anyhow!(
                "Failed to get dashboard when seeding demo data: {}",
                e
            ));
        }
    };
    let mut payload = DashboardDto::from(dashboard.clone());
    payload.layout = Some(vec![
        Layout::new(chart_id_map[&0], notebook_id, 0, 0, 4, 3),
        Layout::new(chart_id_map[&1], notebook_id, 4, 0, 4, 3),
        Layout::new(chart_id_map[&2], notebook_id, 8, 0, 4, 3),
        Layout::new(chart_id_map[&3], notebook_id, 0, 3, 8, 3),
        Layout::new(chart_id_map[&4], notebook_id, 8, 3, 4, 3),
        Layout::new(chart_id_map[&5], notebook_id, 0, 6, 8, 3),
        Layout::new(chart_id_map[&8], notebook_id, 8, 6, 4, 3),
        Layout::new(chart_id_map[&6], notebook_id, 0, 9, 6, 3),
        Layout::new(chart_id_map[&7], notebook_id, 6, 9, 6, 3),
        Layout::new(chart_id_map[&9], notebook_id, 0, 12, 6, 3),
        Layout::new(chart_id_map[&10], notebook_id, 6, 12, 6, 3),
    ]);
    if let Err(e) =
        execute_update_dashboard(app_state, tenant_id, dashboard.id, payload, &system_actor).await
    {
        return Err(anyhow::anyhow!(
            "Failed to update dashboard layout when seeding demo data: {}",
            e
        ));
    }

    let marked_rows = repository::mark_tenant_demo_data_done(
        &app_state.database_connection,
        tenant_id.get_uuid(),
    )
    .await?;
    if marked_rows != 1 {
        anyhow::bail!(
            "Tenant {} demo data could not be marked as done",
            tenant_id.get_uuid()
        );
    }

    info!(
        "Demo data seeded for tenant {}: canvas {}, notebook {}",
        tenant_id.get_uuid(),
        canvas_result.canvas.id,
        notebook_id
    );
    Ok(())
}
