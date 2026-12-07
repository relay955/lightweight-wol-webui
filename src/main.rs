#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
mod db;
mod api;
mod error;
mod module;
mod config;

#[macro_use] extern crate rocket;

#[cfg(windows)]
use std::thread;
use std::io::Write;
use std::fs;
use rocket::fairing::AdHoc;
use rocket::form::FromForm;
use rocket::fs::FileServer;
use rocket::http::Method;
use rocket::serde::{Deserialize, Serialize};
#[cfg(windows)]
use rocket::tokio::runtime::Runtime;
use rocket_cors::{AllowedOrigins, CorsOptions};
use rocket_db_pools::Database;
#[cfg(windows)]
use tray_item::{IconSource, TrayItem};
use crate::config::{CorsConfig, JwtConfig, WolConfig};
use crate::db::{migration::migrate, Db};
use crate::module::jwt::generate_random_secret;

fn update_secret_in_config(secret: &str) -> std::io::Result<()> {
    let config_path = "Rocket.toml";
    let content = fs::read_to_string(config_path)?;
    let updated_content = content.replace(r#"secret = "generate""#, &format!(r#"secret = "{}""#, secret));
    fs::write(config_path, updated_content)?;
    Ok(())
}

fn build_rocket() -> rocket::Rocket<rocket::Build> {
    let mut jwt_config = rocket::Config::figment()
        .extract_inner::<JwtConfig>("jwt")
        .unwrap_or_default();
    let cors_config = rocket::Config::figment()
        .extract_inner::<CorsConfig>("cors")
        .unwrap_or_default();
    let wol_config = rocket::Config::figment()
        .extract_inner::<WolConfig>("wol")
        .unwrap_or_default();

    if jwt_config.secret == "generate" {
        let generated_secret = generate_random_secret();
        if let Err(e) = update_secret_in_config(&generated_secret) {
            eprintln!("Warning: Failed to update Rocket.toml with generated secret: {}", e);
        }
        jwt_config.secret = generated_secret;
    }

    let allowed_origins = if cors_config.allow_origin == "*" {
        AllowedOrigins::all()
    } else {
        AllowedOrigins::some_exact(&[&cors_config.allow_origin])
    };
    
    let cors = CorsOptions::default()
        .allow_credentials(cors_config.allow_credentials)
        .allowed_origins(allowed_origins)
        .allowed_methods(vec![Method::Get, Method::Post, Method::Put, Method::Delete].into_iter().map(From::from).collect())
        .to_cors().unwrap();

    rocket::build()
        .manage(jwt_config)
        .manage(wol_config)
        .manage(module::agent::AgentConnections::default())
        .mount("/api", routes![api::user_api::join,api::user_api::login, 
            api::user_api::profile, api::user_api::change_password, api::user_api::check_first_user,
            api::user_api::get_users, api::user_api::create_user, api::user_api::delete_user,
            api::user_api::assign_device, api::user_api::unassign_device,
            api::device_api::get_devices, api::device_api::create_device,
            api::device_api::update_device, api::device_api::delete_device,
            api::device_api::move_device, api::device_api::get_device,
            api::device_api::wake_device,
            api::device_api::shutdown_device,
            api::agent_api::connect,
        ])
        .register("/", catchers![api::catcher::unauthorized, api::catcher::not_found])
        .attach(Db::init()) // DB 풀 초기화
        .attach(AdHoc::try_on_ignite("Run DB Migrations", |rocket| async {
            let db = match Db::fetch(&rocket){
                Some(db) => db,
                None => return Err(rocket)
            };
            if let Err(error) = migrate(&db.0).await {
                eprintln!("DB migration failed: {error}");
                return Err(rocket);
            }
            Ok(rocket)
        }))
        .attach(AdHoc::on_liftoff("Start Scheduled Boot", |rocket| Box::pin(async move {
            let db = rocket.state::<Db>().expect("Database is initialized");
            let config = rocket.state::<WolConfig>().expect("WOL configuration is loaded");
            rocket::tokio::spawn(module::scheduled_boot::run(
                db.0.clone(), config.broadcast_ip.clone(), rocket.shutdown(),
            ));
        })))
        .attach(cors)
        .mount("/", FileServer::from("./static"))
}

#[cfg(windows)]
fn main() {
    let rt = Runtime::new().expect("Failed to create runtime");

    let rocket_thread = thread::spawn(move || {
        rt.block_on(async {
            if let Err(e) = build_rocket().launch().await {
                eprintln!("Rocket failed: {}", e);
            }
        });
    });

    // 트레이 아이콘 생성
    let mut tray = TrayItem::new("Lightweight WOL WebUI", IconSource::Resource("exe-icon"))
        .expect("Failed to create tray");

    // Quit 메뉴 추가
    let _ = tray.add_menu_item("Quit", || {
        std::process::exit(0);
    });

    let _ = rocket_thread.join();
}

#[cfg(not(windows))]
#[rocket::main]
async fn main() -> Result<(), rocket::Error> {
    build_rocket().launch().await?;
    Ok(())
}
