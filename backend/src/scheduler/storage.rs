use crate::common::AppState;
use crate::scheduler::constants::{
    POSTGRES_DATABASE_URL_PREFIX, SCHEDULER_CHANNEL_SIZE, SCHEDULER_METADATA_TABLE,
    SCHEDULER_NOTIFICATION_STATES_TABLE, SCHEDULER_NOTIFICATION_TABLE,
};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_cron_scheduler::{
    JobScheduler, PostgresMetadataStore, PostgresNotificationStore, PostgresStore, SimpleJobCode,
    SimpleNotificationCode,
};

pub(super) async fn build_job_scheduler(app_state: &AppState) -> anyhow::Result<JobScheduler> {
    let database_url = app_state.config.database_url.to_string();
    if database_url.starts_with(POSTGRES_DATABASE_URL_PREFIX) {
        build_postgres_job_scheduler(database_url).await
    } else {
        Ok(JobScheduler::new().await?)
    }
}

async fn build_postgres_job_scheduler(database_url: String) -> anyhow::Result<JobScheduler> {
    let job_scheduler = JobScheduler::new_with_storage_and_code(
        Box::new(postgres_metadata_store(database_url.clone())),
        Box::new(postgres_notification_store(database_url)),
        Box::new(SimpleJobCode::default()),
        Box::new(SimpleNotificationCode::default()),
        SCHEDULER_CHANNEL_SIZE,
    )
    .await?;
    Ok(job_scheduler)
}

fn postgres_store(database_url: String) -> Arc<RwLock<PostgresStore>> {
    Arc::new(RwLock::new(PostgresStore::Created(database_url)))
}

fn postgres_metadata_store(database_url: String) -> PostgresMetadataStore {
    PostgresMetadataStore {
        store: postgres_store(database_url),
        init_tables: true,
        table: SCHEDULER_METADATA_TABLE.to_string(),
    }
}

fn postgres_notification_store(database_url: String) -> PostgresNotificationStore {
    PostgresNotificationStore {
        store: postgres_store(database_url),
        init_tables: true,
        table: SCHEDULER_NOTIFICATION_TABLE.to_string(),
        states_table: SCHEDULER_NOTIFICATION_STATES_TABLE.to_string(),
    }
}
