use rocket::serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum Role {
    Admin,
    User,
}

#[derive(sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub user_name: String,
    pub password: String,
    pub role: Role,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct UserSummary {
    pub id: i64,
    pub user_name: String,
    pub role: Role,
}

impl User {
    pub async fn get(pool: &SqlitePool, id: i64) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as("SELECT id, user_name, password, role FROM user WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    pub async fn get_by_user_name(
        pool: &SqlitePool,
        user_name: &str,
    ) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as("SELECT id, user_name, password, role FROM user WHERE user_name = ?")
            .bind(user_name)
            .fetch_optional(pool)
            .await
    }

    pub async fn insert(
        pool: &SqlitePool,
        user_name: &str,
        password: &str,
        role: Role,
        first_user_only: bool,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "INSERT INTO user (user_name, password, role)
             SELECT ?, ?, ?
             WHERE NOT EXISTS (SELECT 1 FROM user WHERE ? OR user_name = ?)",
        )
        .bind(user_name)
        .bind(password)
        .bind(role)
        .bind(first_user_only)
        .bind(user_name)
        .execute(pool)
        .await?;
        Ok(result.rows_affected() != 0)
    }

    pub async fn has_any_user(pool: &SqlitePool) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM user)")
            .fetch_one(pool)
            .await
    }

    /** 확인한 해시가 그대로일 때만 새 비밀번호 해시를 저장합니다. */
    pub async fn update_password(
        pool: &SqlitePool,
        id: i64,
        current_hash: &str,
        new_hash: &str,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("UPDATE user SET password = ? WHERE id = ? AND password = ?")
            .bind(new_hash)
            .bind(id)
            .bind(current_hash)
            .execute(pool)
            .await?;
        Ok(result.rows_affected() != 0)
    }

    pub async fn delete(pool: &SqlitePool, id: i64, admin_id: i64) -> Result<bool, sqlx::Error> {
        let mut transaction = pool.begin().await?;
        let deleted = sqlx::query(
            "DELETE FROM user WHERE id = ? AND id <> ?
             AND EXISTS (SELECT 1 FROM user WHERE id = ? AND role = 'admin')",
        )
        .bind(id)
        .bind(admin_id)
        .bind(admin_id)
        .execute(&mut *transaction)
        .await?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        sqlx::query("DELETE FROM token WHERE user_id = ?")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(true)
    }

    pub async fn assigned_devices(pool: &SqlitePool) -> Result<Vec<(i64, i64)>, sqlx::Error> {
        sqlx::query_as("SELECT user_id, device_id FROM user_device ORDER BY user_id, device_id")
            .fetch_all(pool)
            .await
    }

    pub async fn assign_device(
        pool: &SqlitePool,
        user_id: i64,
        device_id: i64,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            "INSERT INTO user_device (user_id, device_id)
             SELECT user.id, device.id FROM user, device
             WHERE user.id = ? AND user.role = 'user' AND device.id = ?
             ON CONFLICT (user_id, device_id) DO UPDATE SET device_id = excluded.device_id",
        )
        .bind(user_id)
        .bind(device_id)
        .execute(pool)
        .await?;
        Ok(result.rows_affected() != 0)
    }

    pub async fn unassign_device(
        pool: &SqlitePool,
        user_id: i64,
        device_id: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM user_device WHERE user_id = ? AND device_id = ?")
            .bind(user_id)
            .bind(device_id)
            .execute(pool)
            .await?;
        Ok(())
    }
}

impl UserSummary {
    pub async fn get(pool: &SqlitePool, id: i64) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as("SELECT id, user_name, role FROM user WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    pub async fn get_all(pool: &SqlitePool) -> Result<Vec<Self>, sqlx::Error> {
        sqlx::query_as("SELECT id, user_name, role FROM user ORDER BY user_name, id")
            .fetch_all(pool)
            .await
    }
}
