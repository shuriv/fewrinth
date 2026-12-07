use sqlx::SqlitePool;

/// Telemetry is disabled in Fewrinth; scrubs any legacy installation ID from SQLite on startup.
pub(crate) async fn scrub(pool: &SqlitePool) {
    if let Err(error) = delete_installation_id(pool).await {
        tracing::warn!("Failed to scrub analytics installation ID: {error}");
    }
}

pub(crate) async fn delete_installation_id(
    pool: &SqlitePool,
) -> crate::Result<()> {
    sqlx::query!(
        "
        DELETE FROM app_analytics
        WHERE id = 0
        ",
    )
    .execute(pool)
    .await?;

    Ok(())
}
