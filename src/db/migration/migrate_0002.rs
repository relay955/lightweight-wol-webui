use sqlx::SqliteConnection;

/** 기존 PC에 기본적으로 비활성화된 예약 부팅 설정을 추가합니다. */
pub(super) async fn run(connection: &mut SqliteConnection) -> Result<(), sqlx::Error> {
    sqlx::query("ALTER TABLE device ADD COLUMN scheduled_boot_enabled INTEGER NOT NULL DEFAULT 0")
        .execute(&mut *connection)
        .await?;
    sqlx::query("ALTER TABLE device ADD COLUMN scheduled_boot_time TEXT NOT NULL DEFAULT '08:00'")
        .execute(&mut *connection)
        .await?;
    sqlx::query("ALTER TABLE device ADD COLUMN last_scheduled_boot_date TEXT")
        .execute(connection)
        .await?;
    Ok(())
}
