use openhome_api::services::hosts::{Action, Probe, Transport};
use std::sync::Mutex;
use uuid::Uuid;

pub struct PreviewHost(Mutex<Probe>);

pub async fn router(db: sqlx::SqlitePool) -> anyhow::Result<axum::Router> {
    let online = || PreviewHost(Mutex::new(Probe::Online(Uuid::new_v4())));
    Ok(openhome_api::routes::hosts::router(
        Some(online()),
        Some(PreviewHost(Mutex::new(Probe::Offline))),
        Some(online()),
        Some(openhome_api::services::hosts::Host::local(online(), db).await?),
    ))
}

impl Transport for PreviewHost {
    fn probe(&self) -> impl Future<Output = Probe> {
        std::future::ready(*self.0.lock().unwrap())
    }
    fn send(&self, action: Action) -> impl Future<Output = bool> {
        *self.0.lock().unwrap() = match action {
            Action::Shutdown => Probe::Offline,
            Action::Wake | Action::Reboot => Probe::Online(Uuid::new_v4()),
        };
        std::future::ready(true)
    }
}
