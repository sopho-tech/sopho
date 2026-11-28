use sea_orm_migration::{
    prelude::*,
    schema::{string, timestamp_with_time_zone, timestamp_with_time_zone_null, uuid, uuid_null},
};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(TenantDemoData::Table)
                    .col(uuid(TenantDemoData::TenantId).primary_key())
                    .col(uuid(TenantDemoData::OwnerUserId))
                    .col(string(TenantDemoData::Status))
                    .col(uuid_null(TenantDemoData::CanvasId))
                    .col(timestamp_with_time_zone_null(TenantDemoData::ClaimedAt))
                    .col(timestamp_with_time_zone(TenantDemoData::CreatedAt))
                    .col(timestamp_with_time_zone(TenantDemoData::UpdatedAt))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tenant_demo_data_status")
                    .table(TenantDemoData::Table)
                    .col(TenantDemoData::Status)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(TenantDemoData::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
pub enum TenantDemoData {
    Table,
    TenantId,
    OwnerUserId,
    Status,
    CanvasId,
    ClaimedAt,
    CreatedAt,
    UpdatedAt,
}
