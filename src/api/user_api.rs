use crate::config::JwtConfig;
use crate::db::token::{Token, TokenOperations};
use crate::db::{
    Db,
    user::{Role, User, UserSummary},
};
use crate::error::{PredefinedApiError, SystemError};
use crate::module::auth::{AuthUser, bulid_cookie};
use crate::module::jwt::create_jwt;
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use rocket::State;
use rocket::http::{CookieJar, Status};
use rocket::serde::{Deserialize, Serialize, json::Json};
use std::collections::HashMap;

#[derive(Serialize)]
#[serde(crate = "rocket::serde")]
pub struct CheckFirstUserRes {
    pub has_user: bool,
}

#[get("/check-first-user")]
pub async fn check_first_user(db: &Db) -> Result<Json<CheckFirstUserRes>, SystemError> {
    let has_user = User::has_any_user(db).await?;
    Ok(Json(CheckFirstUserRes { has_user }))
}

#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct JoinReq {
    pub user_name: String,
    pub password: String,
}

#[post("/join", data = "<request>")]
pub async fn join(db: &Db, request: Json<JoinReq>) -> Result<Status, SystemError> {
    if User::has_any_user(db).await? {
        return Err(PredefinedApiError::Forbidden.get());
    }

    let hash = hash_password(&request.password)?;
    if !User::insert(db, &request.user_name, &hash, Role::Admin, true).await? {
        return Err(PredefinedApiError::Forbidden.get());
    }
    Ok(Status::Ok)
}

fn hash_password(password: &str) -> Result<String, SystemError> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

/** 저장된 해시로 입력한 비밀번호를 확인합니다. */
fn verify_password(password: &str, hash: &str, mismatch: &str) -> Result<(), SystemError> {
    let parsed_hash = argon2::PasswordHash::new(hash)?;
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .map_err(|_| SystemError::APIError(422, 0, mismatch.into()))
}

#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct LoginReq {
    pub user_name: String,
    pub password: String,
}

#[post("/login", data = "<request>")]
pub async fn login(
    db: &Db,
    cookies: &CookieJar<'_>,
    jwt_config: &State<JwtConfig>,
    request: Json<LoginReq>,
) -> Result<Status, SystemError> {
    // 사용자 조회
    let user = User::get_by_user_name(db, &request.user_name)
        .await?
        .ok_or(PredefinedApiError::NotFound.get())?;

    // 비밀번호 검증
    verify_password(
        &request.password,
        &user.password,
        "Username or password does not match",
    )?;

    // JWT 토큰 생성
    let access_token = create_jwt(&user, &jwt_config)?;

    //기존 해당 유저의 만료된 refresh토큰을 모두 제거
    Token::delete_expired_by_user_id(db, user.id).await?;

    // refresh토큰 생성
    let refresh_token = crate::module::auth::generate_refresh_token(&user);
    if !Token::insert(db, &refresh_token).await? {
        return Err(SystemError::APIError(401, 0, "User not found".into()));
    }

    // 쿠키에 토큰 저장
    cookies.add(bulid_cookie(&jwt_config, "accessToken", &access_token));
    cookies.add(bulid_cookie(
        &jwt_config,
        "refreshToken",
        &refresh_token.refresh_token,
    ));

    Ok(Status::Ok)
}

#[get("/profile")]
pub fn profile(auth: AuthUser) -> Json<UserSummary> {
    Json(auth)
}

#[derive(Deserialize)]
pub struct ChangePasswordReq {
    current_password: String,
    new_password: String,
}

/** 로그인한 사용자의 현재 비밀번호를 확인한 뒤 새 비밀번호를 저장합니다. */
#[put("/profile/password", format = "json", data = "<request>")]
pub async fn change_password(
    db: &Db,
    auth: AuthUser,
    request: Json<ChangePasswordReq>,
) -> Result<Status, SystemError> {
    if request.new_password.chars().count() < 8 {
        return Err(SystemError::APIError(
            400,
            0,
            "New password must be at least 8 characters".into(),
        ));
    }

    let user = User::get(db, auth.id)
        .await?
        .ok_or_else(|| PredefinedApiError::NotFound.get())?;
    verify_password(
        &request.current_password,
        &user.password,
        "Current password does not match",
    )?;

    let hash = hash_password(&request.new_password)?;
    if !User::update_password(db, user.id, &user.password, &hash).await? {
        return Err(SystemError::APIError(
            409,
            0,
            "Password changed. Try again with your current password".into(),
        ));
    }
    Ok(Status::NoContent)
}

#[derive(Serialize)]
pub struct ManagedUser {
    #[serde(flatten)]
    account: UserSummary,
    device_ids: Vec<i64>,
}

#[get("/users")]
pub async fn get_users(db: &Db, auth: AuthUser) -> Result<Json<Vec<ManagedUser>>, SystemError> {
    auth.require_admin()?;
    let accounts = UserSummary::get_all(db).await?;
    let mut assignments = HashMap::<i64, Vec<i64>>::new();
    for (user_id, device_id) in User::assigned_devices(db).await? {
        assignments.entry(user_id).or_default().push(device_id);
    }
    Ok(Json(
        accounts
            .into_iter()
            .map(|account| ManagedUser {
                device_ids: assignments.remove(&account.id).unwrap_or_default(),
                account,
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct CreateUserReq {
    user_name: String,
    password: String,
    role: Role,
}

#[post("/users", data = "<request>")]
pub async fn create_user(
    db: &Db,
    auth: AuthUser,
    request: Json<CreateUserReq>,
) -> Result<Status, SystemError> {
    auth.require_admin()?;
    let user_name = request.user_name.trim();
    if user_name.is_empty() || request.password.chars().count() < 8 {
        return Err(SystemError::APIError(
            400,
            0,
            "Username and a password of at least 8 characters are required".into(),
        ));
    }
    let hash = hash_password(&request.password)?;
    if !User::insert(db, user_name, &hash, request.role, false).await? {
        return Err(PredefinedApiError::Duplicated.get());
    }
    Ok(Status::Created)
}

#[delete("/users/<id>")]
pub async fn delete_user(db: &Db, auth: AuthUser, id: i64) -> Result<Status, SystemError> {
    auth.require_admin()?;
    if id == auth.id {
        return Err(SystemError::APIError(
            400,
            0,
            "You cannot delete your own account".into(),
        ));
    }
    if !User::delete(db, id, auth.id).await? {
        return Err(PredefinedApiError::NotFound.get());
    }
    Ok(Status::NoContent)
}

#[put("/users/<id>/devices/<device_id>")]
pub async fn assign_device(
    db: &Db,
    auth: AuthUser,
    id: i64,
    device_id: i64,
) -> Result<Status, SystemError> {
    auth.require_admin()?;
    if !User::assign_device(db, id, device_id).await? {
        return Err(PredefinedApiError::NotFound.get());
    }
    Ok(Status::NoContent)
}

#[delete("/users/<id>/devices/<device_id>")]
pub async fn unassign_device(
    db: &Db,
    auth: AuthUser,
    id: i64,
    device_id: i64,
) -> Result<Status, SystemError> {
    auth.require_admin()?;
    User::unassign_device(db, id, device_id).await?;
    Ok(Status::NoContent)
}

#[cfg(test)]
mod tests;
