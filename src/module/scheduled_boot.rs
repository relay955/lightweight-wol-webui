use chrono::{Local, Timelike};
use rocket::Shutdown;
use rocket::tokio::{select, time::{Instant, MissedTickBehavior, interval_at}};
use sqlx::SqlitePool;
use std::time::Duration;

use crate::db::device::Device;
use crate::module::magic_packet::send_magic_packet;

/** 서버 현지 시각을 확인하고 해당 분에 예약된 PC에 매직 패킷을 보냅니다. */
pub async fn run(pool: SqlitePool, broadcast_ip: String, mut shutdown: Shutdown) {
    let minute = Duration::from_secs(60);
    let now = Local::now();
    let elapsed_in_minute = Duration::new(u64::from(now.second()), now.nanosecond());
    let mut ticks = interval_at(Instant::now() + (minute - elapsed_in_minute), minute);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        select! {
            _ = &mut shutdown => break,
            _ = ticks.tick() => {
                let now = Local::now();
                let date = now.format("%Y-%m-%d").to_string();
                let time = now.format("%H:%M").to_string();
                let devices = match Device::claim_scheduled_boots(&pool, &date, &time).await {
                    Ok(devices) => devices,
                    Err(error) => {
                        eprintln!("Failed to check scheduled boots: {error}");
                        continue;
                    }
                };

                for (id, mac) in devices {
                    if let Err(error) = send_magic_packet(&mac, &broadcast_ip) {
                        eprintln!("Scheduled boot failed for device {id}: {error}");
                    }
                }
            }
        }
    }
}
