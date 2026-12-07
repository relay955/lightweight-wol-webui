use crate::error::SystemError;
use sqlx::SqlitePool;

mod migrate_0001;
mod migrate_0002;

const CURRENT_VERSION: i64 = 2;

/// 신규·기존 DB에 버전 순서대로 변경을 적용합니다.
pub async fn migrate(pool: &SqlitePool) -> Result<(), SystemError> {
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS version (
        id INTEGER PRIMARY KEY CHECK (id = 1), number INTEGER NOT NULL
    )",
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO version (id, number) VALUES (1, 0)")
        .execute(&mut *transaction)
        .await?;
    let version: i64 = sqlx::query_scalar("SELECT number FROM version WHERE id = 1")
        .fetch_one(&mut *transaction)
        .await?;
    // 역할 컬럼으로 버전 번호가 겹치는 레거시 DB 구분
    let has_role: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('user') WHERE name = 'role')",
    )
    .fetch_one(&mut *transaction)
    .await?;
    match (has_role, version) {
        (true, 1..=CURRENT_VERSION) => {}
        (false, 0..=2) => migrate_0001::run(&mut transaction).await?,
        _ => {
            return Err(SystemError::APIError(
                500,
                0,
                "Unsupported database version".into(),
            ));
        }
    }
    if !has_role || version < CURRENT_VERSION {
        migrate_0002::run(&mut transaction).await?;
        sqlx::query("UPDATE version SET number = ? WHERE id = 1")
            .bind(CURRENT_VERSION)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::device::{Device, DeviceOperations, ScheduledBoot, generate_authkey};
    use crate::db::user::{Role, User, UserSummary};

    #[rocket::async_test]
    async fn migrates_legacy_devices_and_preserves_keys_on_rerun() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE device (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
            mac TEXT NOT NULL, ip TEXT NOT NULL, order_num INTEGER NOT NULL
        )",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO device (name, mac, ip, order_num)
            VALUES ('first', 'AA:BB:CC:DD:EE:FF', '', 1), ('second', '00:11:22:33:44:55', '', 2)",
        )
        .execute(&pool)
        .await
        .unwrap();
        migrate(&pool).await.unwrap();
        let before = Device::get_all(&pool, None).await.unwrap();
        assert_eq!(before.len(), 2);
        assert_eq!(before[0].authkey.len(), 64);
        assert_ne!(before[0].authkey, before[1].authkey);
        assert!(!before[0].scheduled_boot.enabled);
        migrate(&pool).await.unwrap();
        let after = Device::get_all(&pool, None).await.unwrap();
        assert_eq!(before[0].authkey, after[0].authkey);
        let version: i64 = sqlx::query_scalar("SELECT number FROM version")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(version, CURRENT_VERSION);
    }

    #[rocket::async_test]
    async fn initializes_fresh_database() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        migrate(&pool).await.unwrap();
        let device = Device {
            id: 0,
            name: "test".into(),
            mac: "AA:BB:CC:DD:EE:FF".into(),
            ip: String::new(),
            order_num: 1,
            authkey: generate_authkey(),
            scheduled_boot: ScheduledBoot::default(),
        };
        let saved = Device::insert(&pool, &device).await.unwrap();
        assert_eq!(saved.authkey, device.authkey);
        assert!(
            Device::update(&pool, saved.id, "updated", &saved.mac, &saved.ip, None, None)
                .await
                .unwrap()
        );
        let updated = Device::get(&pool, saved.id, None).await.unwrap().unwrap();
        assert_eq!(updated.name, "updated");
        assert_eq!(updated.authkey, saved.authkey);
    }

    #[rocket::async_test]
    async fn adds_disabled_scheduled_boot_to_version_one_devices() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        let mut connection = pool.acquire().await.unwrap();
        migrate_0001::run(&mut connection).await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE version (id INTEGER PRIMARY KEY, number INTEGER NOT NULL);
             INSERT INTO version VALUES (1, 1);
             INSERT INTO device (name, mac, ip, order_num, authkey)
             VALUES ('PC', 'AA:BB:CC:DD:EE:FF', '', 1, 'existing-key');",
        )
        .execute(&mut *connection)
        .await
        .unwrap();
        drop(connection);

        migrate(&pool).await.unwrap();
        let device = Device::get(&pool, 1, None).await.unwrap().unwrap();
        assert_eq!(device.authkey, "existing-key");
        assert!(!device.scheduled_boot.enabled);
        assert_eq!(device.scheduled_boot.time, "08:00");
    }

    #[rocket::async_test]
    async fn upgrades_version_two_accounts_and_keeps_existing_device_key() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE version (id INTEGER PRIMARY KEY, number INTEGER NOT NULL);
             INSERT INTO version VALUES (1, 2);
             CREATE TABLE user (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, user_name TEXT NOT NULL, password TEXT NOT NULL
             );
             INSERT INTO user (user_name, password) VALUES ('first', 'hash'), ('second', 'hash');
             CREATE TABLE device (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, mac TEXT NOT NULL,
                 ip TEXT NOT NULL, order_num INTEGER NOT NULL, authkey TEXT NOT NULL UNIQUE
             );
             INSERT INTO device (name, mac, ip, order_num, authkey) VALUES ('PC', '', '', 1, 'existing-key');",
        )
            .execute(&pool)
            .await
            .unwrap();

        migrate(&pool).await.unwrap();
        assert_eq!(User::get(&pool, 1).await.unwrap().unwrap().password, "hash");
        assert!(
            UserSummary::get_all(&pool)
                .await
                .unwrap()
                .iter()
                .all(|user| user.role == Role::Admin)
        );
        assert_eq!(
            Device::get(&pool, 1, None).await.unwrap().unwrap().authkey,
            "existing-key"
        );

        assert!(
            User::insert(&pool, "new-user", "hash", Role::User, false)
                .await
                .unwrap()
        );
        migrate(&pool).await.unwrap();
        assert_eq!(
            User::get_by_user_name(&pool, "new-user")
                .await
                .unwrap()
                .unwrap()
                .role,
            Role::User
        );
        let version: i64 = sqlx::query_scalar("SELECT number FROM version")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(version, CURRENT_VERSION);
    }
}
