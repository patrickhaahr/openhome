use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlx::types::Json;

use super::{Action, Episode, MediaKind, Remote, WatchStatus};

#[derive(Debug, Default, PartialEq, Eq, Clone, Serialize, Deserialize)]
pub(super) struct Snapshot {
    pub planned: bool,
    pub completed: bool,
    pub episodes: BTreeSet<Episode>,
}

impl Snapshot {
    pub fn from_remote(remote: Option<&Remote>) -> Self {
        remote.map_or_else(Self::default, |item| Self {
            planned: item.planned,
            completed: item.completed,
            episodes: item.episodes.iter().copied().collect(),
        })
    }

    pub fn contains(&self, action: Action) -> bool {
        match action {
            Action::Plan => self.planned,
            Action::Unplan => !self.planned,
            Action::Movie => self.completed,
            Action::Episode(e) => self.episodes.contains(&e),
        }
    }

    pub fn confirm(&mut self, action: Action) {
        self.planned = action == Action::Plan;
        match action {
            Action::Movie => self.completed = true,
            Action::Episode(e) => {
                self.episodes.insert(e);
            }
            _ => (),
        }
    }

    fn advanced(&self) -> bool {
        self.completed || !self.episodes.is_empty()
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct Point {
    pub status: WatchStatus,
    pub episode_count: i64,
    pub remote: Json<Snapshot>,
    pub ignored: Json<Snapshot>,
    pub pending: Option<Json<Action>>,
    pub conflict_id: Option<String>,
    pub resolution: Option<String>,
}

pub(super) struct Decision {
    pub status: WatchStatus,
    pub ignored: Snapshot,
    pub actions: Vec<Action>,
    pub conflict: Option<&'static str>,
}

impl Decision {
    fn pause(mut self, message: &'static str) -> Self {
        self.conflict = Some(message);
        self
    }
}

pub(super) fn decide(
    kind: MediaKind,
    status: WatchStatus,
    local: &BTreeSet<Episode>,
    remote: &Snapshot,
    previous: Option<&Point>,
    other_account: bool,
) -> Decision {
    use WatchStatus::{Completed, Planned, Watching};
    let mut result = Decision {
        status,
        ignored: previous.map(|p| p.ignored.0.clone()).unwrap_or_default(),
        actions: vec![],
        conflict: None,
    };
    let mut accept_local = false;
    let mut incoming = previous.is_none();
    if let Some(point) = previous {
        let old = &point.remote.0;
        let editing = status != point.status;
        incoming = remote != old;
        if editing {
            result.ignored.planned = false;
            result.ignored.completed = false;
        }
        if point.conflict_id.is_some() {
            if incoming || editing || usize::try_from(point.episode_count).ok() != Some(local.len())
            {
                return result.pause("Viewing details changed. Review again.");
            }
            match point.resolution.as_deref() {
                Some("local") => {
                    accept_local = true;
                    result.ignored = Snapshot::default();
                }
                Some("remote") => {
                    result.ignored = Snapshot {
                        planned: !remote.planned,
                        completed: !remote.completed,
                        episodes: local.difference(&remote.episodes).copied().collect(),
                    };
                    if remote.completed {
                        result.status = Completed;
                    } else if !remote.episodes.is_empty() && status == Planned {
                        result.status = Watching;
                    }
                    return result;
                }
                _ => return result.pause("Review differences before syncing."),
            }
        } else if let Some(Json(action)) = point.pending
            && !remote.contains(action)
        {
            return result.pause("A Trakt write could not be confirmed. Verify before retrying.");
        } else if !old.episodes.is_subset(&remote.episodes) || (old.completed && !remote.completed)
        {
            return result.pause("Trakt history changed. Local watches were kept.");
        } else if old.planned && !remote.planned && !remote.advanced() && status == Planned {
            return result.pause(
                "Removed from the Trakt watchlist. Keep this plan locally or send it again.",
            );
        } else if editing && status != Completed && remote.completed {
            return result
                .pause("Trakt has this marked watched. Reopening locally keeps Trakt history.");
        } else if editing && incoming && remote.advanced() && status == Planned {
            return result.pause("Both viewing statuses changed.");
        }
    } else if other_account {
        return result.pause("This entry was linked to a different Trakt account.");
    }
    if incoming && !accept_local {
        if remote.completed {
            result.status = Completed;
        } else if !remote.episodes.is_empty() && status == Planned {
            result.status = Watching;
        }
    }
    if remote.planned {
        result.ignored.planned = false;
    }
    if remote.completed {
        result.ignored.completed = false;
    }
    result
        .ignored
        .episodes
        .retain(|e| !remote.episodes.contains(e));
    if result.status == Planned && !remote.planned && !result.ignored.planned {
        result.actions.push(Action::Plan);
    }
    if kind == MediaKind::Movie
        && result.status == Completed
        && !remote.completed
        && !result.ignored.completed
    {
        result.actions.push(Action::Movie);
    }
    result.actions.extend(
        local
            .difference(&remote.episodes)
            .filter(|e| e.season > 0 && !result.ignored.episodes.contains(e))
            .copied()
            .map(Action::Episode),
    );
    result
}
