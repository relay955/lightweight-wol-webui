use rocket::serde::{json::Json, Deserialize, Serialize};
use rocket::http::Status;
use rocket::State;
use validator::Validate;
use crate::api::validate_request;
use crate::module::auth::AuthUser;
use crate::db::Db;
use crate::db::device::{Device, DeviceOperations, MoveDirection, ScheduledBoot, generate_authkey};
use crate::error::{PredefinedApiError, SystemError};
use crate::config::WolConfig;
use crate::module::magic_packet::send_magic_packet;
use crate::module::agent::AgentConnections;

// MAC 주소 정규식 (일반적인 형식: AA:BB:CC:DD:EE:FF 또는 AA-BB-CC-DD-EE-FF)
lazy_static::lazy_static! {
    static ref MAC_ADDRESS_REGEX: regex::Regex = regex::Regex::new(
        r"^([0-9A-Fa-f]{2}[:-]){5}([0-9A-Fa-f]{2})$"
    ).unwrap();
    static ref SCHEDULED_BOOT_TIME_REGEX: regex::Regex = regex::Regex::new(
        r"\A(?:[01][0-9]|2[0-3]):[0-5][0-9]\z"
    ).unwrap();
}

// MAC 주소 검증 함수
fn validate_mac_address(mac: &str) -> Result<(), validator::ValidationError> {
    if MAC_ADDRESS_REGEX.is_match(mac) {
        Ok(())
    } else {
        Err(validator::ValidationError::new("invalid_mac_address"))
    }
}

#[derive(Serialize)]
#[serde(crate = "rocket::serde")]
pub struct GetDeviceRes {
    pub id: i64,
    pub name: String,
    pub mac: String,
    pub ip: String,   
    pub order_num: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authkey: Option<String>,
    pub connected: bool,
    pub scheduled_boot: ScheduledBoot,
}

#[get("/devices")]
pub async fn get_devices(db: &Db, agents: &State<AgentConnections>, auth: AuthUser)
    -> Result<Json<Vec<GetDeviceRes>>, SystemError> {
    let devices = Device::get_all(db, auth.device_assignee()).await?;
    let connected_ids = agents.connected_device_ids();
    let mut device_list = Vec::new();
    for device in devices {
        device_list.push(GetDeviceRes {
            id: device.id,
            name: device.name,
            mac: device.mac,
            ip: device.ip,       
            order_num: device.order_num,
            authkey: auth.device_assignee().is_none().then_some(device.authkey),
            connected: connected_ids.contains(&device.id),
            scheduled_boot: device.scheduled_boot,
        });
    }
    Ok(Json(device_list))
}

#[get("/device/<id>")]
pub async fn get_device(db: &Db, agents: &State<AgentConnections>, auth: AuthUser, id: i64)
    -> Result<Json<GetDeviceRes>, SystemError> {
    let device = Device::get(db, id, auth.device_assignee()).await?
        .ok_or(PredefinedApiError::NotFound.get())?;

    let device_res = GetDeviceRes {
        id: device.id,
        name: device.name,
        mac: device.mac,
        ip: device.ip,       
        order_num: device.order_num,
        authkey: auth.device_assignee().is_none().then_some(device.authkey),
        connected: agents.connected_device_ids().contains(&id),
        scheduled_boot: device.scheduled_boot,
    };
    
    Ok(Json(device_res))
}

#[derive(Deserialize, Validate)]
#[serde(crate = "rocket::serde")]
pub struct PostDeviceReq {
    pub id: Option<i64>,
    #[validate(length(min = 1, message = "이름은 공백일 수 없습니다"))]
    pub name: String,
    #[validate(custom(function = "validate_mac_address", message = "올바른 MAC 주소 형식이 아닙니다 (예: AA:BB:CC:DD:EE:FF)"))]
    pub mac: String,
    pub ip: String,
    pub scheduled_boot: Option<ScheduledBoot>,
}

#[post("/device", data = "<req>")]
pub async fn create_device(db: &Db, auth: AuthUser, req: Json<PostDeviceReq>,
) -> Result<Status, SystemError> {
    auth.require_admin()?;
    validate_request(&*req)?;

    let max_order = Device::get_max_order_num(&db.0).await?;

    let device = Device{
        id: 0,
        name: req.name.clone(),
        mac: req.mac.clone(),
        ip: req.ip.to_string(),       
        order_num: max_order + 1,
        authkey: generate_authkey(),
        scheduled_boot: ScheduledBoot::default(),
    };
    Device::insert(db,&device).await?;
    Ok(Status::Ok)
}


#[put("/device", data = "<req>")]
pub async fn update_device(db: &Db, auth: AuthUser, req: Json<PostDeviceReq>)
                           -> Result<Status, SystemError> {
    validate_request(&*req)?;
    if req.scheduled_boot.as_ref().is_some_and(|boot| !SCHEDULED_BOOT_TIME_REGEX.is_match(&boot.time)) {
        return Err(SystemError::APIError(400, 0, "예약 부팅 시간은 HH:MM 형식이어야 합니다.".into()));
    }
    
    let id = req.id.ok_or_else(|| PredefinedApiError::InvalidRequest.get())?;
    if !Device::update(
        db, id, &req.name, &req.mac, &req.ip, req.scheduled_boot.as_ref(), auth.device_assignee(),
    ).await? {
        return Err(PredefinedApiError::NotFound.get());
    }
    Ok(Status::Ok)
}

#[delete("/device/<id>")]
pub async fn delete_device(db: &Db, auth: AuthUser, id: i64) -> Result<Status, SystemError> {
    auth.require_admin()?;
    Device::delete(&db.0, id).await?;
    Ok(Status::Ok)
}

#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct MoveDeviceReq {
    pub id: i64,
    pub direction: String, // "up" or "down"
}

#[put("/device/move", data = "<req>")]
pub async fn move_device(db: &Db, auth: AuthUser,req: Json<MoveDeviceReq>,
) -> Result<Status, SystemError> {
    auth.require_admin()?;
    let direction = match req.direction.to_lowercase().as_str() {
        "up" => MoveDirection::Up,
        "down" => MoveDirection::Down,
        _ => return Err(SystemError::APIError(400, 0, "Invalid direction. Use 'up' or 'down'".to_string())),
    };

    Device::move_order(db, req.id, direction).await?;
    Ok(Status::Ok)
}

#[post("/device/wake/<id>")]
pub async fn wake_device(db: &Db, wol_config: &State<WolConfig>, auth: AuthUser, id: i64)
                         -> Result<Status, SystemError> {
    let device = Device::get(db, id, auth.device_assignee()).await?
        .ok_or(PredefinedApiError::NotFound.get())?;

    send_magic_packet(&device.mac, &wol_config.broadcast_ip)?;
    Ok(Status::Ok)
}

/// 로그인한 사용자의 장치 종료 요청을 연결된 에이전트에 전달합니다.
#[post("/device/shutdown/<id>")]
pub async fn shutdown_device(db: &Db, agents: &State<AgentConnections>, auth: AuthUser, id: i64)
    -> Result<Status, SystemError> {
    Device::get(db, id, auth.device_assignee()).await?.ok_or(PredefinedApiError::NotFound.get())?;
    agents.shutdown(id).await?;
    Ok(Status::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::user::Role;

    #[rocket::async_test]
    async fn scheduled_boot_uses_saved_hour_and_minute_once_per_day() {
        let db = Db(sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap());
        crate::db::migration::migrate(&db.0).await.unwrap();
        let agents = AgentConnections::default();
        let user = || AuthUser { id: 1, user_name: "test".into(), role: Role::Admin };
        let mac = "AA:BB:CC:DD:EE:FF".to_string();
        let request = |id, scheduled_boot| Json(PostDeviceReq {
            id,
            name: "PC".into(),
            mac: mac.clone(),
            ip: String::new(),
            scheduled_boot,
        });
        let schedule = |enabled, time: &str| Some(ScheduledBoot { enabled, time: time.into() });

        create_device(&db, user(), request(None, None)).await.unwrap();
        assert!(Device::claim_scheduled_boots(&db, "2026-12-07", "08:00").await.unwrap().is_empty());

        let error = update_device(&db, user(), request(Some(1), schedule(true, "24:00")))
            .await.unwrap_err();
        assert!(matches!(error, SystemError::APIError(400, ..)));

        update_device(&db, user(), request(Some(1), schedule(true, "07:30"))).await.unwrap();
        update_device(&db, user(), request(Some(1), None)).await.unwrap();

        let device = get_device(&db, State::from(&agents), user(), 1).await.unwrap().0;
        assert!(device.scheduled_boot.enabled);
        assert_eq!(device.scheduled_boot.time, "07:30");
        assert!(Device::claim_scheduled_boots(&db, "2026-12-07", "07:29").await.unwrap().is_empty());
        assert_eq!(
            Device::claim_scheduled_boots(&db, "2026-12-07", "07:30").await.unwrap(),
            vec![(1, mac.clone())],
        );
        assert!(Device::claim_scheduled_boots(&db, "2026-12-07", "07:30").await.unwrap().is_empty());
        assert_eq!(
            Device::claim_scheduled_boots(&db, "2026-12-08", "07:30").await.unwrap(),
            vec![(1, mac.clone())],
        );

        update_device(&db, user(), request(Some(1), schedule(false, "07:30"))).await.unwrap();
        let device = get_device(&db, State::from(&agents), user(), 1).await.unwrap().0;
        assert!(!device.scheduled_boot.enabled);
        assert_eq!(device.scheduled_boot.time, "07:30");
        assert!(Device::claim_scheduled_boots(&db, "2026-12-09", "07:30").await.unwrap().is_empty());
    }

    #[rocket::async_test]
    async fn device_queries_reflect_agent_connection_lifecycle() {
        let db = Db(sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap());
        crate::db::migration::migrate(&db.0).await.unwrap();
        sqlx::query("INSERT INTO device (name, mac, ip, order_num, authkey) VALUES ('test', '', '', 1, ?)")
            .bind(generate_authkey()).execute(&db.0).await.unwrap();
        let agents = AgentConnections::default();
        let state = State::from(&agents);
        let user = || AuthUser { id: 1, user_name: "test".into(), role: Role::Admin };
        assert!(!get_devices(&db, state, user()).await.unwrap().0[0].connected);
        let (registration, receiver) = agents.register(1);
        assert!(get_devices(&db, state, user()).await.unwrap().0[0].connected);
        assert!(get_device(&db, state, user(), 1).await.unwrap().connected);
        drop(receiver);
        assert!(!get_devices(&db, state, user()).await.unwrap().0[0].connected);
        drop(registration);
        assert!(!get_device(&db, state, user(), 1).await.unwrap().connected);
    }

    #[rocket::async_test]
    async fn shutdown_reports_offline_agent() {
        let db = Db(sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap());
        crate::db::migration::migrate(&db.0).await.unwrap();
        sqlx::query("INSERT INTO device (name, mac, ip, order_num, authkey) VALUES ('test', '', '', 1, ?)")
            .bind(generate_authkey()).execute(&db.0).await.unwrap();
        let agents = AgentConnections::default();
        let user = AuthUser { id: 1, user_name: "test".into(), role: Role::Admin };
        let error = shutdown_device(&db, State::from(&agents), user, 1).await.unwrap_err();
        assert!(matches!(error, SystemError::APIError(503, _, message)
            if message.contains("연결되어 있지 않습니다")));
    }
}
