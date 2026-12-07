use rocket::serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use rand_core::{OsRng, RngCore};

/// OS 난수로 256비트 기기 인증 키를 생성합니다.
pub fn generate_authkey() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub mac: String,
    pub ip: String,
    pub order_num: i64,
    pub authkey: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDirection { Up, Down }

#[async_trait::async_trait]
pub trait DeviceOperations {
    async fn get_all(pool: &SqlitePool, assignee: Option<i64>) -> Result<Vec<Device>, sqlx::Error>;
    async fn get(pool: &SqlitePool, id: i64, assignee: Option<i64>) -> Result<Option<Device>, sqlx::Error>;
    async fn get_max_order_num(pool: &SqlitePool) -> Result<i64, sqlx::Error>;
    async fn insert(pool: &SqlitePool, device: &Device) -> Result<Device, sqlx::Error>;
    async fn update(
        pool: &SqlitePool, id: i64, name: &str, mac: &str, ip: &str, assignee: Option<i64>,
    ) -> Result<bool, sqlx::Error>;
    async fn delete(pool: &SqlitePool, id: i64) -> Result<(), sqlx::Error>;
    async fn move_order(pool: &SqlitePool, id: i64, direction: MoveDirection) -> Result<bool, sqlx::Error>;
}

#[async_trait::async_trait]
impl DeviceOperations for Device {
    async fn get_all(pool: &SqlitePool, assignee: Option<i64>) -> Result<Vec<Device>, sqlx::Error> {
        sqlx::query_as::<_, Device>(
            "SELECT * FROM device WHERE (?1 IS NULL OR id IN (
                SELECT device_id FROM user_device WHERE user_id = ?1
             )) ORDER BY order_num",
        )
            .bind(assignee)
            .fetch_all(pool)
            .await
    }

    async fn get(pool: &SqlitePool, id: i64, assignee: Option<i64>) -> Result<Option<Device>, sqlx::Error> {
        sqlx::query_as::<_, Device>(
            "SELECT * FROM device WHERE id = ?1 AND (?2 IS NULL OR id IN (
                SELECT device_id FROM user_device WHERE user_id = ?2
             ))",
        )
            .bind(id)
            .bind(assignee)
            .fetch_optional(pool)
            .await
    }

    async fn get_max_order_num(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
        let result: Option<(Option<i64>,)> = sqlx::query_as("SELECT MAX(order_num) FROM device")
            .fetch_optional(pool)
            .await?;

        Ok(result.and_then(|r| r.0).unwrap_or(0))
    }

    async fn insert(pool: &SqlitePool, device: &Device) -> Result<Device, sqlx::Error> {
        let result = sqlx::query(
            "INSERT INTO device (name, mac, ip, order_num, authkey) VALUES (?, ?, ?, ?, ?)"
        )
            .bind(&device.name)
            .bind(&device.mac)
            .bind(&device.ip)           
            .bind(device.order_num)
            .bind(&device.authkey)
            .execute(pool)
            .await?;

        let id = result.last_insert_rowid();

        Ok(Device {
            id,
            name: device.name.clone(),
            mac: device.mac.clone(),
            ip: device.ip.clone(),
            order_num: device.order_num,
            authkey: device.authkey.clone(),
        })
    }

    async fn update(
        pool: &SqlitePool, id: i64, name: &str, mac: &str, ip: &str, assignee: Option<i64>,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "UPDATE device SET name = ?1, mac = ?2, ip = ?3
             WHERE id = ?4 AND (?5 IS NULL OR id IN (
                SELECT device_id FROM user_device WHERE user_id = ?5
             ))",
        )
            .bind(name)
            .bind(mac)
            .bind(ip)
            .bind(id)
            .bind(assignee)
            .execute(pool)
            .await?;
        Ok(result.rows_affected() != 0)
    }

    async fn delete(pool: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM device WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await?;

        Ok(())
    }

    async fn move_order(pool: &SqlitePool, id: i64, direction: MoveDirection) -> Result<bool, sqlx::Error> {
        // 현재 항목 조회
        let current = match Self::get(pool, id, None).await? {
            Some(device) => device,
            None => return Ok(false),
        };

        // 방향에 따라 SQL 쿼리 선택
        let query = match direction {
            MoveDirection::Up => "SELECT * FROM device WHERE order_num < ? ORDER BY order_num DESC LIMIT 1",
            MoveDirection::Down => "SELECT * FROM device WHERE order_num > ? ORDER BY order_num ASC LIMIT 1",
        };

        // 인접한 항목 조회
        let adjacent: Option<Device> = sqlx::query_as::<_, Device>(query)
            .bind(current.order_num)
            .fetch_optional(pool)
            .await?;

        if let Some(adjacent) = adjacent {
            // order_num 교환
            let temp_order = current.order_num;

            sqlx::query("UPDATE device SET order_num = ? WHERE id = ?")
                .bind(adjacent.order_num)
                .bind(current.id)
                .execute(pool)
                .await?;

            sqlx::query("UPDATE device SET order_num = ? WHERE id = ?")
                .bind(temp_order)
                .bind(adjacent.id)
                .execute(pool)
                .await?;

            Ok(true)
        } else {
            Ok(false)
        }
    }
}
