use super::{Action, Host, Operation, Probe, Request, Transport};
use sqlx::SqlitePool;
use std::{sync::Arc, time::Duration};
use tokio::time::Instant;

impl<T: Transport> Host<T> {
    pub async fn local(transport: T, db: SqlitePool) -> anyhow::Result<Arc<Self>> {
        let record = sqlx::query_as::<_, (String, String, i64)>(
            "SELECT operation_id,boot_id,unixepoch()-requested_at FROM local_reboot \
             WHERE unixepoch()-requested_at BETWEEN 0 AND 119",
        )
        .fetch_optional(&db)
        .await?;
        let host = Arc::new(Self::build("lili", transport, Some(db)));
        if let Some((id, boot, elapsed)) = record {
            let request = Request {
                action: Action::Reboot,
                id: id.parse()?,
            };
            let mut state = host.state.lock().await;
            let initial = Probe::Online(boot.parse()?);
            state.operation = Operation::Pending(request, initial);
            let current = host.probe().await;
            state.last = current;
            state.checked = Some(Instant::now());
            state.operation.observe(current, initial);
            if matches!(state.operation, Operation::Pending(..)) {
                tokio::spawn(
                    host.clone()
                        .observe(request, Duration::from_secs(120 - u64::try_from(elapsed)?)),
                );
            }
        }
        Ok(host)
    }

    pub(super) async fn save_reboot(&self, request: Request, initial: Probe) -> sqlx::Result<()> {
        if let (Some(db), Action::Reboot, Probe::Online(boot)) =
            (&self.local_db, request.action, initial)
        {
            sqlx::query("INSERT OR REPLACE INTO local_reboot(id,operation_id,boot_id,requested_at) VALUES(1,?,?,unixepoch())")
                .bind(request.id.to_string()).bind(boot.to_string()).execute(db).await?;
        }
        Ok(())
    }
}
