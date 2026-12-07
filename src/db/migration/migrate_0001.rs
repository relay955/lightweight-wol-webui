use crate::{db::device::generate_authkey, error::SystemError};
use sqlx::SqliteConnection;

pub(super) async fn run(connection: &mut SqliteConnection) -> Result<(), SystemError> {
    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS user (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_name VARCHAR(20) NOT NULL,
            password VARCHAR(255) NOT NULL
        )"#,
    )
    .execute(&mut *connection)
    .await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS token (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            refresh_token VARCHAR(20) NOT NULL,
            expire_at datetime NOT NULL
        )"#,
    )
    .execute(&mut *connection)
    .await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS device (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name VARCHAR(255) NOT NULL,
            mac VARCHAR(17) NOT NULL,
            ip VARCHAR(20) NOT NULL,
            order_num INTEGER NOT NULL
        )"#,
    )
    .execute(&mut *connection)
    .await?;

    let has_authkey: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('device') WHERE name = 'authkey')",
    )
    .fetch_one(&mut *connection)
    .await?;
    if !has_authkey {
        add_device_keys(connection).await?;
    }

    sqlx::query(
        "ALTER TABLE user ADD COLUMN role TEXT NOT NULL DEFAULT 'user'
        CHECK (role IN ('admin', 'user'))",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query("UPDATE user SET role = 'admin'")
        .execute(&mut *connection)
        .await?;
    sqlx::query(
        "CREATE TABLE user_device (
        user_id INTEGER NOT NULL REFERENCES user(id) ON DELETE CASCADE,
        device_id INTEGER NOT NULL REFERENCES device(id) ON DELETE CASCADE,
        PRIMARY KEY (user_id, device_id)
    )",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query("CREATE INDEX user_device_by_device ON user_device(device_id)")
        .execute(&mut *connection)
        .await?;
    Ok(())
}

async fn add_device_keys(connection: &mut SqliteConnection) -> Result<(), SystemError> {
    sqlx::query("ALTER TABLE device ADD COLUMN authkey TEXT NOT NULL DEFAULT ''")
        .execute(&mut *connection)
        .await?;
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM device")
        .fetch_all(&mut *connection)
        .await?;
    for id in ids {
        sqlx::query("UPDATE device SET authkey = ? WHERE id = ?")
            .bind(generate_authkey())
            .bind(id)
            .execute(&mut *connection)
            .await?;
    }
    sqlx::query("CREATE UNIQUE INDEX device_authkey ON device(authkey)")
        .execute(&mut *connection)
        .await?;
    Ok(())
}
