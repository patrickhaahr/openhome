use crate::{
    error::error_response,
    services::hosts::{Action, Failure, Host, Transport},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::sync::Arc;

type Registry<T> = Arc<[Option<Arc<Host<T>>>; 4]>;

pub fn router<T: Transport>(
    nika: Option<T>,
    zaza: Option<T>,
    vivi: Option<T>,
    lili: Option<Arc<Host<T>>>,
) -> Router {
    Router::new()
        .route("/api/hosts/{host}/status", get(status::<T>))
        .route("/api/hosts/{host}/{action}", post(dispatch::<T>))
        .with_state(Arc::new([
            nika.map(|t| Host::new("nika", t)),
            zaza.map(|t| Host::new("zaza", t)),
            vivi.map(|t| Host::new("vivi", t)),
            lili,
        ]))
}
fn lookup<T>(registry: &Registry<T>, name: &str) -> Result<Arc<Host<T>>, crate::error::AppError> {
    use crate::error::AppError;
    let index = match name {
        "nika" => 0,
        "zaza" => 1,
        "vivi" => 2,
        "lili" => 3,
        _ => return Err(AppError::NotFound("Unknown host".into())),
    };
    registry[index].clone().ok_or_else(|| {
        AppError::ServiceUnavailable("Host power controls are not configured".into())
    })
}
async fn status<T: Transport>(
    State(registry): State<Registry<T>>,
    Path(name): Path<String>,
) -> crate::error::Result<impl IntoResponse> {
    Ok(Json(lookup(&registry, &name)?.status().await))
}
async fn dispatch<T: Transport>(
    State(registry): State<Registry<T>>,
    Path((name, command)): Path<(String, String)>,
) -> crate::error::Result<Response> {
    let host = lookup(&registry, &name)?;
    let action = match command.as_str() {
        "wake" if matches!(name.as_str(), "nika" | "zaza") => Action::Wake,
        "shutdown" => Action::Shutdown,
        "reboot" => Action::Reboot,
        _ => {
            return Err(crate::error::AppError::NotFound(
                "Unknown host action".into(),
            ));
        }
    };
    let task = tokio::spawn(async move {
        let result = host.dispatch(action).await;
        tracing::info!(host=name,?action,result=?result.as_ref().err(),"Host power request");
        result
    });
    Ok(match task.await.map_err(anyhow::Error::from)? {
        Ok(status) => (StatusCode::ACCEPTED, Json(status)).into_response(),
        Err(Failure::Conflict) => error_response(
            StatusCode::CONFLICT,
            None,
            "Host state does not allow this action",
        ),
        Err(Failure::RateLimit) => error_response(
            StatusCode::TOO_MANY_REQUESTS,
            None,
            "Wait 30 seconds before another power action",
        ),
        Err(Failure::Dispatch) => {
            error_response(StatusCode::BAD_GATEWAY, None, "Could not confirm dispatch")
        }
    })
}
