use crate::common::errors::ConnectionGuardError;
use crate::connection::constants::ConnectionStatus;
use crate::database::constants::{
    DEMO_DATABASE_FILE_PATH, DEMO_DATABASE_STATUS_QUERY, DEMO_POOL_MAX_CONNECTIONS,
    DEMO_QUERY_PROGRESS_CHECK_INSTRUCTIONS, DEMO_QUERY_TIME_LIMIT_SECONDS,
    DEMO_REFUSED_STATEMENT_KEYWORDS,
};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqlitePoolOptions};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::OnceCell;

pub type DemoDatabasePool = Arc<OnceCell<SqlitePool>>;

pub fn new_demo_database_pool() -> DemoDatabasePool {
    Arc::new(OnceCell::new())
}

async fn start_query_time_limit(
    session: &mut SqliteConnection,
    query_time_limit: Duration,
) -> Result<(), sqlx::Error> {
    let deadline = Instant::now() + query_time_limit;
    session
        .lock_handle()
        .await?
        .set_progress_handler(DEMO_QUERY_PROGRESS_CHECK_INSTRUCTIONS, move || {
            Instant::now() < deadline
        });
    Ok(())
}

async fn open_demo_database_pool(query_time_limit: Duration) -> Result<SqlitePool, sqlx::Error> {
    let connect_options = SqliteConnectOptions::new()
        .filename(DEMO_DATABASE_FILE_PATH)
        .read_only(true)
        .create_if_missing(false);
    SqlitePoolOptions::new()
        .max_connections(DEMO_POOL_MAX_CONNECTIONS)
        .after_connect(move |opened_session, _connection_metadata| {
            Box::pin(start_query_time_limit(opened_session, query_time_limit))
        })
        .before_acquire(move |idle_session, _connection_metadata| {
            Box::pin(async move {
                start_query_time_limit(idle_session, query_time_limit).await?;
                Ok(true)
            })
        })
        .after_release(|_released_connection, _connection_metadata| Box::pin(async { Ok(false) }))
        .connect_with(connect_options)
        .await
}

pub async fn get_demo_database_pool(
    demo_database_pool: &DemoDatabasePool,
) -> Result<SqlitePool, sqlx::Error> {
    demo_database_pool
        .get_or_try_init(|| {
            open_demo_database_pool(Duration::from_secs(DEMO_QUERY_TIME_LIMIT_SECONDS))
        })
        .await
        .cloned()
}

pub fn ensure_demo_statement_is_permitted(query: &str) -> Result<(), ConnectionGuardError> {
    let is_keyword_character =
        |character: char| character.is_ascii_alphanumeric() || character == '_';
    for word in query.split(|character: char| !is_keyword_character(character)) {
        if let Some(refused_keyword) = DEMO_REFUSED_STATEMENT_KEYWORDS
            .iter()
            .find(|refused_keyword| word.eq_ignore_ascii_case(refused_keyword))
        {
            return Err(ConnectionGuardError::DemoStatementNotAllowed {
                keyword: refused_keyword,
            });
        }
    }
    Ok(())
}

pub async fn get_connection_status(demo_database_pool: &DemoDatabasePool) -> ConnectionStatus {
    let Ok(opened_pool) = get_demo_database_pool(demo_database_pool).await else {
        return ConnectionStatus::Failed;
    };
    match sqlx::query(DEMO_DATABASE_STATUS_QUERY)
        .fetch_optional(&opened_pool)
        .await
    {
        Ok(Some(_status_row)) => ConnectionStatus::Active,
        Ok(None) | Err(_) => ConnectionStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ensure_demo_statement_is_permitted, get_demo_database_pool, new_demo_database_pool,
        open_demo_database_pool,
    };
    use crate::common::errors::ConnectionGuardError;
    use sqlx::Row;
    use std::time::{Duration, Instant};

    const DEMO_ORDER_COUNT: i64 = 10000;
    const ORDER_COUNT_QUERY: &str = "select count(1) as order_count from orders";

    async fn count_orders(executor: impl sqlx::SqliteExecutor<'_>) -> i64 {
        sqlx::query(ORDER_COUNT_QUERY)
            .fetch_one(executor)
            .await
            .expect("count the demo orders")
            .get("order_count")
    }

    #[test]
    fn demo_statements_that_reach_other_files_are_refused() {
        for refused_statement in [
            "ATTACH '/data/db.sqlite' AS other",
            "select 1; attach database '/data/db.sqlite' as other; select * from other.user",
            "VACUUM INTO '/tmp/copy.db'",
            "vacuum",
            "DETACH other",
            "PRAGMA temp_store_directory = '/tmp'",
            "select 1;\n\tPrAgMa query_only = 0",
            "/* comment */ATTACH'/data/db.sqlite'AS other",
        ] {
            assert!(
                matches!(
                    ensure_demo_statement_is_permitted(refused_statement),
                    Err(ConnectionGuardError::DemoStatementNotAllowed { .. })
                ),
                "{refused_statement:?} was not refused"
            );
        }
    }

    #[test]
    fn ordinary_demo_queries_are_permitted() {
        for permitted_statement in [
            "select count(1) from orders",
            "WITH monthly AS (select 1 as attached_count) select * from monthly",
            "select product_id as vacuumed, 'pragmatic' as label from products",
            "select strftime('%Y-%m', order_purchase_timestamp) from orders",
        ] {
            assert!(
                ensure_demo_statement_is_permitted(permitted_statement).is_ok(),
                "{permitted_statement:?} was refused"
            );
        }
    }

    #[tokio::test]
    async fn the_demo_database_refuses_statements_that_change_data() {
        let demo_database_pool = new_demo_database_pool();
        let opened_pool = get_demo_database_pool(&demo_database_pool)
            .await
            .expect("open the demo database");
        for changing_statement in [
            "UPDATE orders SET order_status = 'tampered'",
            "DELETE FROM orders",
            "CREATE TABLE intruder (id INTEGER)",
            "DROP TABLE orders",
        ] {
            assert!(
                sqlx::query(changing_statement)
                    .execute(&opened_pool)
                    .await
                    .is_err(),
                "{changing_statement} was not refused"
            );
        }
        assert_eq!(count_orders(&opened_pool).await, DEMO_ORDER_COUNT);
    }

    #[tokio::test]
    async fn a_temporary_view_does_not_outlive_its_session() {
        let demo_database_pool = new_demo_database_pool();
        let opened_pool = get_demo_database_pool(&demo_database_pool)
            .await
            .expect("open the demo database");
        for _session in 0..8 {
            let mut pooled_connection = opened_pool.acquire().await.expect("acquire a session");
            sqlx::query("CREATE TEMP VIEW orders AS SELECT 1 AS order_id")
                .execute(&mut *pooled_connection)
                .await
                .expect("a temporary view can be created inside one session");
            assert_eq!(count_orders(&mut *pooled_connection).await, 1);
        }
        for _session in 0..8 {
            assert_eq!(count_orders(&opened_pool).await, DEMO_ORDER_COUNT);
        }
    }

    #[tokio::test]
    async fn a_query_that_never_ends_is_stopped_at_the_time_limit() {
        let opened_pool = open_demo_database_pool(Duration::from_millis(300))
            .await
            .expect("open the demo database");
        let started_at = Instant::now();

        let endless_query = sqlx::query(
            "WITH RECURSIVE counter(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM counter) SELECT count(1) FROM counter",
        )
        .fetch_all(&opened_pool)
        .await;

        assert!(endless_query.is_err());
        assert!(started_at.elapsed() < Duration::from_secs(5));
        tokio::time::sleep(Duration::from_millis(400)).await;
        for _session in 0..4 {
            assert_eq!(count_orders(&opened_pool).await, DEMO_ORDER_COUNT);
        }
    }

    #[tokio::test]
    async fn the_same_pool_is_handed_out_every_time() {
        let demo_database_pool = new_demo_database_pool();
        let first_pool = get_demo_database_pool(&demo_database_pool)
            .await
            .expect("open the demo database");
        first_pool.close().await;
        let second_pool = get_demo_database_pool(&demo_database_pool)
            .await
            .expect("read the opened demo database pool");
        assert!(second_pool.is_closed());
    }
}
