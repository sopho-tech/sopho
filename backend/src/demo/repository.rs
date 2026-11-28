use crate::common::time_utils;
use crate::demo::constants::DemoDataStatus;
use crate::entity::tenant_demo_data;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbErr,
    EntityTrait, QueryFilter, QueryOrder, Set,
};
use uuid::Uuid;

pub async fn find_tenant_demo_data(
    database_connection: &DatabaseConnection,
    tenant_id: Uuid,
) -> Result<Option<tenant_demo_data::Model>, DbErr> {
    tenant_demo_data::Entity::find_by_id(tenant_id)
        .one(database_connection)
        .await
}

pub async fn insert_pending_tenant_demo_data(
    database_connection: &impl ConnectionTrait,
    tenant_id: Uuid,
    owner_user_id: Uuid,
) -> Result<tenant_demo_data::Model, DbErr> {
    tenant_demo_data::ActiveModel {
        tenant_id: Set(tenant_id),
        owner_user_id: Set(owner_user_id),
        status: Set(DemoDataStatus::Pending.as_str().to_string()),
        canvas_id: Set(None),
        claimed_at: Set(Some(time_utils::now_utc_into())),
        created_at: Set(time_utils::now_utc_into()),
        updated_at: Set(time_utils::now_utc_into()),
    }
    .insert(database_connection)
    .await
}

pub async fn list_pending_tenant_demo_data(
    database_connection: &DatabaseConnection,
) -> Result<Vec<tenant_demo_data::Model>, DbErr> {
    tenant_demo_data::Entity::find()
        .filter(tenant_demo_data::Column::Status.eq(DemoDataStatus::Pending.as_str()))
        .order_by_asc(tenant_demo_data::Column::CreatedAt)
        .all(database_connection)
        .await
}

pub async fn claim_pending_tenant_demo_data(
    database_connection: &DatabaseConnection,
    tenant_id: Uuid,
    claims_older_than: Option<sea_orm::prelude::DateTimeWithTimeZone>,
) -> Result<u64, DbErr> {
    let mut claim = tenant_demo_data::Entity::update_many()
        .col_expr(
            tenant_demo_data::Column::ClaimedAt,
            Expr::value(Some(time_utils::now_utc_into::<
                sea_orm::prelude::DateTimeWithTimeZone,
            >())),
        )
        .filter(tenant_demo_data::Column::TenantId.eq(tenant_id))
        .filter(tenant_demo_data::Column::Status.eq(DemoDataStatus::Pending.as_str()));
    if let Some(claims_older_than) = claims_older_than {
        claim = claim.filter(
            Condition::any()
                .add(tenant_demo_data::Column::ClaimedAt.is_null())
                .add(tenant_demo_data::Column::ClaimedAt.lt(claims_older_than)),
        );
    }
    Ok(claim.exec(database_connection).await?.rows_affected)
}

pub async fn release_tenant_demo_data_claim(
    database_connection: &DatabaseConnection,
    tenant_id: Uuid,
) -> Result<u64, DbErr> {
    let update_result = tenant_demo_data::Entity::update_many()
        .col_expr(
            tenant_demo_data::Column::ClaimedAt,
            Expr::value(Option::<sea_orm::prelude::DateTimeWithTimeZone>::None),
        )
        .filter(tenant_demo_data::Column::TenantId.eq(tenant_id))
        .filter(tenant_demo_data::Column::Status.eq(DemoDataStatus::Pending.as_str()))
        .exec(database_connection)
        .await?;
    Ok(update_result.rows_affected)
}

pub async fn record_seeded_canvas(
    database_connection: &impl ConnectionTrait,
    tenant_id: Uuid,
    canvas_id: Uuid,
) -> Result<u64, DbErr> {
    let update_result = tenant_demo_data::Entity::update_many()
        .col_expr(tenant_demo_data::Column::CanvasId, Expr::value(canvas_id))
        .col_expr(
            tenant_demo_data::Column::UpdatedAt,
            Expr::value(time_utils::now_utc_into::<
                sea_orm::prelude::DateTimeWithTimeZone,
            >()),
        )
        .filter(tenant_demo_data::Column::TenantId.eq(tenant_id))
        .exec(database_connection)
        .await?;
    Ok(update_result.rows_affected)
}

pub async fn mark_tenant_demo_data_done(
    database_connection: &DatabaseConnection,
    tenant_id: Uuid,
) -> Result<u64, DbErr> {
    let update_result = tenant_demo_data::Entity::update_many()
        .col_expr(
            tenant_demo_data::Column::Status,
            Expr::value(DemoDataStatus::Done.as_str().to_string()),
        )
        .col_expr(
            tenant_demo_data::Column::UpdatedAt,
            Expr::value(time_utils::now_utc_into::<
                sea_orm::prelude::DateTimeWithTimeZone,
            >()),
        )
        .filter(tenant_demo_data::Column::TenantId.eq(tenant_id))
        .filter(tenant_demo_data::Column::Status.eq(DemoDataStatus::Pending.as_str()))
        .exec(database_connection)
        .await?;
    Ok(update_result.rows_affected)
}
