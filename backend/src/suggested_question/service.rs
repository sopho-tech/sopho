use super::dto::SuggestedQuestionDto;
use super::repository;
use crate::ai::suggested_questions_agent;
use crate::ai_configuration::error::AiAccessError;
use crate::ai_configuration::service as ai_configuration_service;
use crate::ai_usage::datatypes::{AiAccess, AiCallContext};
use crate::authorization::constants::Action;
use crate::authorization::dto::Actor;
use crate::authorization::dto::{TenantContext, TenantId};
use crate::authorization::errors::AuthorizationError;
use crate::authorization::service as authorization_service;
use crate::common::AppState;
use crate::common::time_utils;
use crate::connection::service as connection_service;
use crate::data_catalog;
use crate::entity;
use crate::feature_flag::constants::FeatureFlag;
use crate::feature_flag::service as feature_flag_service;
use crate::request_trace::constants::SUGGESTED_QUESTION_REFRESH_JOB;
use crate::request_trace::service as request_trace_service;
use crate::suggested_question::errors::SuggestedQuestionError;
use crate::tenant::service as tenant_service;
use chrono::Utc;
use sea_orm::TransactionTrait;
use uuid::Uuid;

use tracing::{Instrument, error, info};

const STALE_AFTER_HOURS: i64 = 24;

pub async fn list_for_connection(
    app_state: &AppState,
    tenant_context: &TenantContext,
    connection_id: Uuid,
) -> Result<Vec<SuggestedQuestionDto>, SuggestedQuestionError> {
    let subject = connection_service::load_authorization_subject(
        app_state,
        tenant_context.tenant_id(),
        connection_id,
    )
    .await
    .map_err(|_| SuggestedQuestionError::Unauthorized(AuthorizationError::NotReachable))?;
    authorization_service::require_access(app_state, tenant_context, &subject, Action::Read)
        .await?;

    let rows = repository::find_for_connection(
        &app_state.database_connection,
        tenant_context.tenant_id(),
        connection_id,
    )
    .await?;
    Ok(rows.into_iter().map(SuggestedQuestionDto::from).collect())
}

fn is_stale(generated_at: sea_orm::prelude::DateTimeWithTimeZone) -> bool {
    let now = time_utils::now_utc();
    now.signed_duration_since(generated_at.with_timezone(&Utc))
        > chrono::Duration::hours(STALE_AFTER_HOURS)
}

pub fn is_background_refresh_enabled(app_state: &AppState) -> bool {
    feature_flag_service::is_feature_enabled(
        app_state,
        FeatureFlag::BackgroundSuggestedQuestionRefresh,
    )
}

pub async fn run_startup_refresh(app_state: &AppState) {
    if is_background_refresh_enabled(app_state) {
        refresh_all_stale_for_every_tenant(app_state).await;
    }
}

pub async fn refresh_all_stale_for_every_tenant(app_state: &AppState) {
    let tenant_ids = match tenant_service::list_active_tenant_ids(app_state).await {
        Ok(tenant_ids) => tenant_ids,
        Err(listing_error) => {
            error!("suggested_question: failed to list tenants: {listing_error}");
            return;
        }
    };
    for tenant_id in tenant_ids {
        let job_span = request_trace_service::background_job_span_for_tenant(
            SUGGESTED_QUESTION_REFRESH_JOB,
            tenant_id,
        );
        let tenant_id = TenantId::from_system_unchecked(tenant_id);
        refresh_all_stale(app_state, &tenant_id, &Actor::system())
            .instrument(job_span)
            .await;
    }
}

pub async fn refresh_all_stale(app_state: &AppState, tenant_id: &TenantId, actor: &Actor) {
    let ai_access = match ai_configuration_service::resolve_ai_access(app_state, tenant_id).await {
        Ok(ai_access) => ai_access,
        Err(
            ai_access_error @ (AiAccessError::NotConfigured
            | AiAccessError::NotLive
            | AiAccessError::PlatformAiAllowanceUsed),
        ) => {
            info!("suggested_question: skipping refresh: {ai_access_error}");
            return;
        }
        Err(ai_access_error) => {
            error!("suggested_question: AI access could not be resolved: {ai_access_error}");
            return;
        }
    };

    let connections =
        match connection_service::execute_get_all_connections(app_state, tenant_id).await {
            Ok(c) => c,
            Err(e) => {
                error!("suggested_question: failed to load connections: {e}");
                return;
            }
        };

    for connection in connections {
        if connection_service::is_demo_connection(&connection) {
            continue;
        }
        let latest = repository::latest_generated_at(
            &app_state.database_connection,
            tenant_id,
            connection.id,
        )
        .await;
        let needs_refresh = match latest {
            Ok(Some(ts)) => is_stale(ts),
            Ok(None) => true,
            Err(e) => {
                error!(
                    "suggested_question: staleness check failed for {}: {e}",
                    connection.id
                );
                continue;
            }
        };
        if !needs_refresh {
            continue;
        }

        if let Err(e) = regenerate(app_state, tenant_id, &connection, actor, &ai_access).await {
            error!(
                "suggested_question: regen failed for connection {}: {e}",
                connection.id
            );
        } else {
            info!(
                "suggested_question: regenerated questions for connection {}",
                connection.id
            );
        }
    }
}

async fn regenerate(
    app_state: &AppState,
    tenant_id: &TenantId,
    connection: &entity::connection::Model,
    actor: &Actor,
    ai_access: &AiAccess,
) -> anyhow::Result<()> {
    let catalog = data_catalog::get_data_catalog_of_connection(app_state, connection).await?;
    let call_context = AiCallContext::for_background_work(tenant_id.clone(), ai_access.clone());
    let questions = suggested_questions_agent::suggest_questions(
        app_state,
        &call_context,
        connection,
        &catalog,
    )
    .await?;
    if questions.is_empty() {
        anyhow::bail!("no questions generated");
    }
    replace_batch(
        &app_state.database_connection,
        tenant_id,
        connection.id,
        questions,
        actor,
    )
    .await?;
    Ok(())
}

pub async fn replace_with_fixed_questions(
    app_state: &AppState,
    tenant_id: &TenantId,
    connection_id: Uuid,
    questions: Vec<String>,
    actor: &Actor,
) -> Result<(), sea_orm::DbErr> {
    replace_batch(
        &app_state.database_connection,
        tenant_id,
        connection_id,
        questions,
        actor,
    )
    .await
}

async fn replace_batch(
    db: &sea_orm::DatabaseConnection,
    tenant_id: &TenantId,
    connection_id: Uuid,
    questions: Vec<String>,
    actor: &Actor,
) -> Result<(), sea_orm::DbErr> {
    let now = time_utils::now_utc_into();
    let txn = db.begin().await?;
    repository::delete_for_connection(&txn, tenant_id, connection_id).await?;
    for question_text in questions {
        repository::insert(&txn, tenant_id, connection_id, question_text, now, actor).await?;
    }
    txn.commit().await
}
