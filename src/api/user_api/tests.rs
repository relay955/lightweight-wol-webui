use super::*;
use crate::{
    api::device_api, config::WolConfig, db::migration::migrate, module::agent::AgentConnections,
};
use rocket::{
    fairing::AdHoc,
    http::{ContentType, Cookie},
    local::asynchronous::{Client, LocalResponse},
};
use rocket_db_pools::Database;
use serde_json::{Value, json};

async fn login_cookie(client: &Client, user_name: &str) -> Cookie<'static> {
    let response = login_with_password(client, user_name, "test-password").await;
    assert_eq!(response.status(), Status::Ok);
    response
        .cookies()
        .get("accessToken")
        .unwrap()
        .clone()
        .into_owned()
}

async fn login_with_password<'a>(
    client: &'a Client,
    user_name: &str,
    password: &str,
) -> LocalResponse<'a> {
    client
        .post("/api/login")
        .header(ContentType::JSON)
        .body(json!({"user_name": user_name, "password": password}).to_string())
        .dispatch()
        .await
}

async fn test_client() -> Client {
    let figment = rocket::Config::figment()
        .merge(("databases.sqlite.url", "sqlite::memory:"))
        .merge(("databases.sqlite.max_connections", 1));
    Client::untracked(
        rocket::custom(figment)
            .manage(JwtConfig::default())
            .manage(WolConfig::default())
            .manage(AgentConnections::default())
            .attach(Db::init())
            .attach(AdHoc::try_on_ignite("Migrate test DB", |rocket| async {
                migrate(&Db::fetch(&rocket).unwrap().0).await.unwrap();
                Ok(rocket)
            }))
            .mount(
                "/api",
                routes![
                    join,
                    login,
                    profile,
                    change_password,
                    get_users,
                    create_user,
                    delete_user,
                    assign_device,
                    unassign_device,
                    device_api::get_devices,
                    device_api::get_device,
                    device_api::create_device,
                    device_api::update_device,
                    device_api::delete_device,
                    device_api::move_device,
                    device_api::wake_device,
                    device_api::shutdown_device,
                ],
            ),
    )
    .await
    .unwrap()
}

#[rocket::async_test]
async fn enforces_roles_and_device_assignments_on_api_requests() {
    let client = test_client().await;
    let setup = json!({"user_name": "admin", "password": "test-password"}).to_string();
    assert_eq!(
        client
            .post("/api/join")
            .header(ContentType::JSON)
            .body(&setup)
            .dispatch()
            .await
            .status(),
        Status::Ok
    );
    assert_eq!(
        client
            .post("/api/join")
            .header(ContentType::JSON)
            .body(&setup)
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    let admin = login_cookie(&client, "admin").await;
    let admin_profile = client
        .get("/api/profile")
        .cookie(admin.clone())
        .dispatch()
        .await
        .into_json::<Value>()
        .await
        .unwrap();
    assert_eq!(admin_profile["role"], "admin");

    let account =
        json!({"user_name": "member", "password": "test-password", "role": "user"}).to_string();
    assert_eq!(
        client
            .post("/api/users")
            .cookie(admin.clone())
            .header(ContentType::JSON)
            .body(&account)
            .dispatch()
            .await
            .status(),
        Status::Created
    );
    let member = login_cookie(&client, "member").await;
    let device = json!({"name": "PC", "mac": "AA:BB:CC:DD:EE:FF", "ip": ""}).to_string();
    for _ in 0..2 {
        assert_eq!(
            client
                .post("/api/device")
                .cookie(admin.clone())
                .header(ContentType::JSON)
                .body(&device)
                .dispatch()
                .await
                .status(),
            Status::Ok
        );
    }
    assert_eq!(
        client
            .get("/api/users")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .post("/api/users")
            .cookie(member.clone())
            .header(ContentType::JSON)
            .body(&account)
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .delete("/api/users/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .post("/api/device")
            .cookie(member.clone())
            .header(ContentType::JSON)
            .body(&device)
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .delete("/api/device/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .put("/api/device/move")
            .cookie(member.clone())
            .header(ContentType::JSON)
            .body(r#"{"id":1,"direction":"down"}"#)
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .put("/api/users/2/devices/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );
    assert_eq!(
        client
            .delete("/api/users/2/devices/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::Forbidden
    );

    let not_found = Status::UnprocessableEntity;
    assert_eq!(
        client
            .get("/api/device/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        not_found
    );
    assert_eq!(
        client
            .post("/api/device/wake/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        not_found
    );
    assert_eq!(
        client
            .post("/api/device/shutdown/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        not_found
    );

    for _ in 0..2 {
        assert_eq!(
            client
                .put("/api/users/2/devices/1")
                .cookie(admin.clone())
                .dispatch()
                .await
                .status(),
            Status::NoContent
        );
    }
    let accounts = client
        .get("/api/users")
        .cookie(admin.clone())
        .dispatch()
        .await
        .into_json::<Value>()
        .await
        .unwrap();
    assert_eq!(accounts[1]["device_ids"], json!([1]));
    assert!(accounts[1].get("password").is_none());

    let inventory = client
        .get("/api/devices")
        .cookie(member.clone())
        .dispatch()
        .await
        .into_json::<Vec<Value>>()
        .await
        .unwrap();
    assert_eq!(inventory.len(), 1);
    assert_eq!(inventory[0]["id"], 1);
    assert!(inventory[0].get("authkey").is_none());
    let details = client
        .get("/api/device/1")
        .cookie(admin.clone())
        .dispatch()
        .await
        .into_json::<Value>()
        .await
        .unwrap();
    assert!(details["authkey"].is_string());

    let edit =
        |id| json!({"id": id, "name": "Updated", "mac": "AA:BB:CC:DD:EE:FF", "ip": ""}).to_string();
    assert_eq!(
        client
            .put("/api/device")
            .cookie(member.clone())
            .header(ContentType::JSON)
            .body(edit(1))
            .dispatch()
            .await
            .status(),
        Status::Ok
    );
    assert_eq!(
        client
            .put("/api/device")
            .cookie(member.clone())
            .header(ContentType::JSON)
            .body(edit(2))
            .dispatch()
            .await
            .status(),
        not_found
    );
    assert_eq!(
        client
            .post("/api/device/shutdown/1")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::ServiceUnavailable
    );

    assert_eq!(
        client
            .delete("/api/users/2/devices/1")
            .cookie(admin.clone())
            .dispatch()
            .await
            .status(),
        Status::NoContent
    );
    assert_eq!(
        client
            .put("/api/device")
            .cookie(member.clone())
            .header(ContentType::JSON)
            .body(edit(1))
            .dispatch()
            .await
            .status(),
        not_found
    );
    assert_eq!(
        client
            .put("/api/users/2/devices/2")
            .cookie(admin.clone())
            .dispatch()
            .await
            .status(),
        Status::NoContent
    );
    assert_eq!(
        client
            .delete("/api/device/2")
            .cookie(admin.clone())
            .dispatch()
            .await
            .status(),
        Status::Ok
    );
    let empty = client
        .get("/api/devices")
        .cookie(member.clone())
        .dispatch()
        .await
        .into_json::<Vec<Value>>()
        .await
        .unwrap();
    assert!(empty.is_empty());

    assert_eq!(
        client
            .put("/api/users/2/devices/1")
            .cookie(admin.clone())
            .dispatch()
            .await
            .status(),
        Status::NoContent
    );
    assert_eq!(
        client
            .delete("/api/users/2")
            .cookie(admin)
            .dispatch()
            .await
            .status(),
        Status::NoContent
    );
    assert_eq!(
        client
            .get("/api/profile")
            .cookie(member)
            .dispatch()
            .await
            .status(),
        Status::Unauthorized
    );
    let db = Db::fetch(client.rocket()).unwrap();
    assert!(User::assigned_devices(db).await.unwrap().is_empty());
    let token_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM token WHERE user_id = 2")
        .fetch_one(&db.0)
        .await
        .unwrap();
    assert_eq!(token_count, 0);
}

#[rocket::async_test]
async fn password_change_requires_authentication_and_only_updates_the_signed_in_account() {
    let client = test_client().await;
    let setup = json!({"user_name": "admin", "password": "test-password"});
    assert_eq!(
        client
            .post("/api/join")
            .json(&setup)
            .dispatch()
            .await
            .status(),
        Status::Ok
    );
    let admin = login_cookie(&client, "admin").await;
    let account = json!({"user_name": "member", "password": "test-password", "role": "user"});
    assert_eq!(
        client
            .post("/api/users")
            .cookie(admin.clone())
            .json(&account)
            .dispatch()
            .await
            .status(),
        Status::Created
    );
    let member = login_cookie(&client, "member").await;

    let change = |current_password, new_password| {
        client.put("/api/profile/password").json(&json!({
            "current_password": current_password,
            "new_password": new_password
        }))
    };
    assert_eq!(
        change("test-password", "member-password")
            .dispatch()
            .await
            .status(),
        Status::Unauthorized
    );
    assert_eq!(
        change("wrong-password", "member-password")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::UnprocessableEntity
    );
    assert_eq!(
        change("test-password", "short")
            .cookie(member.clone())
            .dispatch()
            .await
            .status(),
        Status::BadRequest
    );
    assert_eq!(
        change("test-password", "member-password")
            .cookie(member)
            .dispatch()
            .await
            .status(),
        Status::NoContent
    );
    assert_eq!(
        login_with_password(&client, "member", "test-password")
            .await
            .status(),
        Status::UnprocessableEntity
    );
    assert_eq!(
        login_with_password(&client, "member", "member-password")
            .await
            .status(),
        Status::Ok
    );

    assert_eq!(
        change("test-password", "admin-password")
            .cookie(admin)
            .dispatch()
            .await
            .status(),
        Status::NoContent
    );
    assert_eq!(
        login_with_password(&client, "admin", "admin-password")
            .await
            .status(),
        Status::Ok
    );
}
