mod local;
mod network;
pub use network::Network;

use serde::Serialize;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Mutex,
    time::{Instant, sleep, timeout},
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Wake,
    Shutdown,
    Reboot,
}

#[derive(Clone, Copy)]
pub enum Probe {
    Online(Uuid),
    Offline,
    Unknown,
}

pub trait Transport: Send + Sync + 'static {
    fn probe(&self) -> impl Future<Output = Probe> + Send;
    fn send(&self, action: Action) -> impl Future<Output = bool> + Send;
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Completed,
    Failed,
    TimedOut,
}

#[derive(Clone, Copy)]
struct Request {
    action: Action,
    id: Uuid,
}

#[derive(Clone, Copy)]
enum Operation {
    Idle,
    Pending(Request, Probe),
    Finished(Request, Outcome, Instant),
}

impl Operation {
    fn observe(&mut self, current: Probe, previous: Probe) {
        if let Self::Pending(request, initial) = *self {
            let done = match (request.action, initial, current) {
                (Action::Wake, _, Probe::Online(_)) => true,
                (Action::Shutdown, _, Probe::Offline) => matches!(previous, Probe::Offline),
                (Action::Reboot, Probe::Online(old), Probe::Online(new)) => old != new,
                _ => false,
            };
            if done {
                *self = Self::Finished(request, Outcome::Completed, Instant::now());
            }
        }
    }
}

#[derive(Serialize)]
pub struct Status {
    host: &'static str,
    status: &'static str,
    action: Option<Action>,
    phase: &'static str,
    operation_id: Option<Uuid>,
}

struct State {
    operation: Operation,
    last: Probe,
    checked: Option<Instant>,
}

pub struct Host<T> {
    name: &'static str,
    transport: T,
    local_db: Option<sqlx::SqlitePool>,
    state: Mutex<State>,
    dispatch_lock: Mutex<()>,
}

#[derive(Debug)]
pub enum Failure {
    Conflict,
    RateLimit,
    Dispatch,
}

impl<T: Transport> Host<T> {
    pub fn new(name: &'static str, transport: T) -> Arc<Self> {
        Arc::new(Self::build(name, transport, None))
    }
    fn build(name: &'static str, transport: T, local_db: Option<sqlx::SqlitePool>) -> Self {
        Self {
            local_db,
            name,
            transport,
            dispatch_lock: Mutex::new(()),
            state: Mutex::new(State {
                operation: Operation::Idle,
                last: Probe::Unknown,
                checked: None,
            }),
        }
    }
    fn snapshot(&self, s: &State) -> Status {
        let (request, phase) = match s.operation {
            Operation::Idle => (None, "idle"),
            Operation::Pending(a, _) => (Some(a), "pending"),
            Operation::Finished(a, outcome, _) => (
                Some(a),
                match outcome {
                    Outcome::Completed => "completed",
                    Outcome::Failed => "failed",
                    Outcome::TimedOut => "timed_out",
                },
            ),
        };
        Status {
            host: self.name,
            status: match s.last {
                Probe::Online(_) => "online",
                Probe::Offline => "offline",
                Probe::Unknown => "unknown",
            },
            action: request.map(|r| r.action),
            operation_id: request.map(|r| r.id),
            phase,
        }
    }
    async fn probe(&self) -> Probe {
        timeout(Duration::from_secs(5), self.transport.probe())
            .await
            .unwrap_or(Probe::Unknown)
    }
    pub async fn status(&self) -> Status {
        let mut s = self.state.lock().await;
        if !matches!(s.operation, Operation::Pending(..))
            && s.checked
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            s.last = self.probe().await;
            s.checked = Some(Instant::now());
        }
        self.snapshot(&s)
    }
    pub async fn dispatch(self: Arc<Self>, action: Action) -> Result<Status, Failure> {
        let guard = self
            .dispatch_lock
            .try_lock()
            .map_err(|_| Failure::Conflict)?;
        let mut s = self.state.lock().await;
        match s.operation {
            Operation::Pending(..) => return Err(Failure::Conflict),
            Operation::Finished(_, _, at) if at.elapsed() < Duration::from_secs(30) => {
                return Err(Failure::RateLimit);
            }
            _ => (),
        }
        let initial = self.probe().await;
        s.last = initial;
        s.checked = Some(Instant::now());
        if !matches!(
            (action, initial),
            (Action::Wake, Probe::Offline) | (Action::Shutdown | Action::Reboot, Probe::Online(_))
        ) {
            return Err(Failure::Conflict);
        }
        let request = Request {
            action,
            id: Uuid::new_v4(),
        };
        if !timeout(Duration::from_secs(6), self.transport.send(action))
            .await
            .unwrap_or(false)
        {
            s.operation = Operation::Finished(request, Outcome::Failed, Instant::now());
            return Err(Failure::Dispatch);
        }
        s.operation = Operation::Pending(request, initial);
        let response = self.snapshot(&s);
        let saved = self.save_reboot(request, initial).await;
        drop(s);
        drop(guard);
        tokio::spawn(self.observe(request, Duration::from_secs(120)));
        saved.map_err(|_| Failure::Dispatch)?;
        Ok(response)
    }
    async fn observe(self: Arc<Self>, request: Request, remaining: Duration) {
        let check = async {
            loop {
                sleep(Duration::from_secs(3)).await;
                let current = self.probe().await;
                let mut s = self.state.lock().await;
                let previous = s.last;
                s.operation.observe(current, previous);
                s.last = current;
                s.checked = Some(Instant::now());
                if !matches!(s.operation, Operation::Pending(..)) {
                    return Outcome::Completed;
                }
            }
        };
        let outcome = timeout(remaining, check).await.unwrap_or(Outcome::TimedOut);
        if matches!(outcome, Outcome::TimedOut) {
            self.state.lock().await.operation =
                Operation::Finished(request, outcome, Instant::now());
        }
        tracing::info!(
            host = self.name,
            action = ?request.action, operation_id = %request.id,
            ?outcome,
            "Host power observation finished"
        );
    }
}
