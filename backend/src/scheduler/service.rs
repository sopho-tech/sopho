use crate::common::AppState;
use crate::demo::service as demo_service;
use crate::scheduler::constants::{DEMO_DATA_RETRY_CRON, SUGGESTED_QUESTION_DAILY_CRON};
use crate::scheduler::storage;
use crate::suggested_question::service as suggested_question_service;
use tokio_cron_scheduler::{Job, JobScheduler};
use tracing::{error, info};

pub async fn start(app_state: AppState) {
    tokio::spawn(run_startup_jobs(app_state.clone()));
    tokio::spawn(async move {
        if let Err(start_error) = start_job_scheduler(&app_state).await {
            error!("scheduler failed to start: {start_error}");
        }
    });
}

pub async fn is_any_job_scheduled(app_state: &AppState) -> anyhow::Result<bool> {
    let mut job_scheduler = build_job_scheduler_with_jobs(app_state).await?;
    Ok(job_scheduler.time_till_next_job().await?.is_some())
}

async fn run_startup_jobs(app_state: AppState) {
    suggested_question_service::run_startup_refresh(&app_state).await;
    demo_service::retry_pending_demo_data(&app_state).await;
}

async fn start_job_scheduler(app_state: &AppState) -> anyhow::Result<()> {
    let job_scheduler = build_job_scheduler_with_jobs(app_state).await?;
    job_scheduler.start().await?;
    info!("scheduler started");
    Ok(())
}

async fn build_job_scheduler_with_jobs(app_state: &AppState) -> anyhow::Result<JobScheduler> {
    let job_scheduler = storage::build_job_scheduler(app_state).await?;
    if suggested_question_service::is_background_refresh_enabled(app_state) {
        job_scheduler
            .add(suggested_question_refresh_job(app_state)?)
            .await?;
    }
    if demo_service::is_demo_data_for_new_tenants_enabled(app_state) {
        job_scheduler.add(demo_data_retry_job(app_state)?).await?;
    }
    Ok(job_scheduler)
}

fn suggested_question_refresh_job(app_state: &AppState) -> anyhow::Result<Job> {
    let job_state = app_state.clone();
    let job = Job::new_async(
        SUGGESTED_QUESTION_DAILY_CRON,
        move |_job_id, _job_scheduler| {
            let job_state = job_state.clone();
            Box::pin(async move {
                suggested_question_service::refresh_all_stale_for_every_tenant(&job_state).await;
            })
        },
    )?;
    Ok(job)
}

fn demo_data_retry_job(app_state: &AppState) -> anyhow::Result<Job> {
    let job_state = app_state.clone();
    let job = Job::new_async(DEMO_DATA_RETRY_CRON, move |_job_id, _job_scheduler| {
        let job_state = job_state.clone();
        Box::pin(async move {
            demo_service::retry_pending_demo_data(&job_state).await;
        })
    })?;
    Ok(job)
}
