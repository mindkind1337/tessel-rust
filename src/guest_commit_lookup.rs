//! Lazy guest commit checks: no navigation or clipboard side effects on hover.
use super::{CommitFiles, Reply, Scope};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};

const MAX_CACHE: usize = 2000;
const MAX_RUNNING: usize = 4;
const MAX_QUEUE: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Unknown,
    Pending,
    Found(String),
    Missing,
    Failed,
}
impl State {
    pub fn tooltip(&self, french: bool) -> String {
        match (self, french) {
            (Self::Found(id), true) => {
                format!("{id}\nClic : afficher le commit. Ctrl+clic : copier le hash complet.")
            }
            (Self::Found(id), false) => {
                format!("{id}\nClick: show commit. Ctrl+click: copy the full hash.")
            }
            (Self::Pending, true) => "Vérification du commit…".into(),
            (Self::Pending, false) => "Checking commit…".into(),
            (Self::Missing, true) => "Ce commit est introuvable dans ce projet.".into(),
            (Self::Missing, false) => "This commit is not available in this project.".into(),
            (Self::Failed, true) => {
                "Vérification indisponible. Réessayez dans quelques secondes.".into()
            }
            (Self::Failed, false) => "Lookup unavailable. Try again in a few seconds.".into(),
            (_, true) => "Vérifier ce commit dans le projet du volet".into(),
            (_, false) => "Check this commit in the pane’s project".into(),
        }
    }
}
struct Entry {
    state: State,
    at: Instant,
}
struct Pending {
    hash: String,
    receiver: Receiver<Reply>,
    deadline: Instant,
}
#[derive(Default)]
pub struct Cache {
    scope: Option<Scope>,
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
    queue: VecDeque<String>,
    pending: Vec<Pending>,
}
impl Cache {
    pub fn bind(&mut self, scope: Option<Scope>) -> bool {
        if self.scope == scope {
            return false;
        }
        *self = Self {
            scope,
            ..Self::default()
        };
        true
    }
    pub fn busy(&self) -> bool {
        !self.pending.is_empty() || !self.queue.is_empty()
    }
    pub fn state(&self, scope: Scope, hash: &str, now: Instant) -> State {
        if self.scope != Some(scope) {
            return State::Unknown;
        }
        if self.queue.iter().any(|h| h == hash) || self.pending.iter().any(|p| p.hash == hash) {
            return State::Pending;
        }
        self.entries.get(hash).map_or(State::Unknown, |e| {
            let ttl = match e.state {
                State::Missing => Some(60),
                State::Failed => Some(10),
                _ => None,
            };
            if ttl.is_some_and(|seconds| {
                now.saturating_duration_since(e.at) >= Duration::from_secs(seconds)
            }) {
                State::Unknown
            } else {
                e.state.clone()
            }
        })
    }
    pub fn request(&mut self, scope: Scope, hash: &str, now: Instant) -> bool {
        if self.scope != Some(scope)
            || !(7..=40).contains(&hash.len())
            || !hash.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
        {
            return false;
        }
        if self.state(scope, hash, now) != State::Unknown {
            return true;
        }
        if self.queue.len() >= MAX_QUEUE {
            return false;
        }
        self.queue.push_back(hash.into());
        true
    }
    fn remember(&mut self, hash: String, state: State, now: Instant) {
        self.order.retain(|h| h != &hash);
        self.order.push_back(hash.clone());
        self.entries.insert(hash, Entry { state, at: now });
        while self.order.len() > MAX_CACHE {
            if let Some(old) = self.order.pop_front() {
                self.entries.remove(&old);
            }
        }
    }
    pub fn poll(
        &mut self,
        now: Instant,
        mut send: impl FnMut(Value) -> Result<Receiver<Reply>, String>,
    ) -> bool {
        let Some(scope) = self.scope else {
            return false;
        };
        let mut changed = false;
        let mut i = 0;
        while i < self.pending.len() {
            let reply = match self.pending[i].receiver.try_recv() {
                Ok(reply) => Some(reply),
                Err(TryRecvError::Empty) if now < self.pending[i].deadline => {
                    i += 1;
                    continue;
                }
                Err(_) => None,
            };
            let p = self.pending.remove(i);
            let state = match reply {
                Some(Ok(value))
                    if value["resolved"] == true
                        && value["requested"].as_str() == Some(p.hash.as_str())
                        && value.get("commit").is_some_and(Value::is_null) =>
                {
                    State::Missing
                }
                Some(Ok(value)) => {
                    let id = value["commit"]
                        .as_str()
                        .filter(|id| {
                            matches!(id.len(), 40 | 64)
                                && id.starts_with(&p.hash)
                                && id.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
                        })
                        .map(str::to_owned);
                    match id {
                        Some(id)
                            if (value["resolved"] == true
                                && value["requested"].as_str() == Some(p.hash.as_str()))
                                || CommitFiles::parse(value, &id).is_some() =>
                        {
                            State::Found(id)
                        }
                        _ => State::Failed,
                    }
                }
                _ => State::Failed,
            };
            self.remember(p.hash, state, now);
            changed = true;
        }
        while self.pending.len() < MAX_RUNNING {
            let Some(hash) = self.queue.pop_front() else {
                break;
            };
            match send(
                json!({"op":"scm.commitFiles","projectId":scope.project,"commit":hash,"resolveOnly":true}),
            ) {
                Ok(receiver) => self.pending.push(Pending {
                    hash,
                    receiver,
                    deadline: now + Duration::from_secs(25),
                }),
                Err(_) => self.remember(hash, State::Failed, now),
            }
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share::GuestRpcError;
    use std::sync::mpsc;
    fn scope() -> Scope {
        Scope {
            session: 7,
            project: 2,
        }
    }
    fn response(hash: &str) -> Reply {
        Ok(
            json!({"commit":format!("{hash}{}", "0".repeat(40-hash.len())),"entries":[],"hidden":0,"truncated":false}),
        )
    }
    fn deliver(cache: &mut Cache, hash: &str, now: Instant, reply: Reply) {
        assert!(cache.request(scope(), hash, now));
        cache.poll(now, |payload| {
            assert_eq!(payload["projectId"], 2);
            let (tx, rx) = mpsc::channel();
            tx.send(reply.clone()).unwrap();
            Ok(rx)
        });
        cache.poll(now, |_| panic!("duplicate request"));
    }
    #[test]
    fn confirmed_commits_persist_but_missing_and_failed_checks_expire_separately() {
        let now = Instant::now();
        let mut cache = Cache::default();
        cache.bind(Some(scope()));
        deliver(&mut cache, "abc1234", now, response("abc1234"));
        deliver(
            &mut cache,
            "abc1235",
            now,
            Ok(json!({"resolved":true,"requested":"abc1235","commit":null})),
        );
        deliver(
            &mut cache,
            "abc1236",
            now,
            Err(GuestRpcError::Host("Temporary busy condition".into())),
        );
        assert!(matches!(
            cache.state(scope(), "abc1234", now + Duration::from_secs(999)),
            State::Found(_)
        ));
        assert_eq!(
            cache.state(scope(), "abc1235", now + Duration::from_secs(59)),
            State::Missing
        );
        assert_eq!(
            cache.state(scope(), "abc1235", now + Duration::from_secs(60)),
            State::Unknown
        );
        assert_eq!(
            cache.state(scope(), "abc1236", now + Duration::from_secs(9)),
            State::Failed
        );
        assert_eq!(
            cache.state(scope(), "abc1236", now + Duration::from_secs(10)),
            State::Unknown
        );
    }
    #[test]
    fn hover_checks_coalesce_queue_and_never_run_more_than_four_requests() {
        let now = Instant::now();
        let mut cache = Cache::default();
        cache.bind(Some(scope()));
        for _ in 0..50 {
            assert!(cache.request(scope(), "abc1234", now));
        }
        for n in 0..63 {
            assert!(cache.request(scope(), &format!("a{n:06x}"), now));
        }
        assert!(!cache.request(scope(), "ffff123", now));
        let mut pending = Vec::new();
        cache.poll(now, |payload| {
            let (tx, rx) = mpsc::channel();
            pending.push((payload, tx));
            Ok(rx)
        });
        assert_eq!(pending.len(), 4);
        cache.poll(now, |_| panic!("more than four"));
        for (payload, tx) in pending {
            tx.send(response(payload["commit"].as_str().unwrap()))
                .unwrap();
        }
        let mut next = Vec::new();
        cache.poll(now, |_| {
            let (tx, rx) = mpsc::channel();
            next.push(tx);
            Ok(rx)
        });
        assert_eq!(next.len(), 4);
        assert!(matches!(
            cache.state(scope(), "abc1234", now),
            State::Found(_)
        ));
    }
    #[test]
    fn scope_change_discards_late_results_and_cached_commits() {
        let now = Instant::now();
        let mut cache = Cache::default();
        cache.bind(Some(scope()));
        deliver(&mut cache, "abc1234", now, response("abc1234"));
        cache.request(scope(), "abc1235", now);
        let (tx, rx) = mpsc::channel();
        let mut rx = Some(rx);
        cache.poll(now, |_| Ok(rx.take().unwrap()));
        let next = Scope {
            session: 8,
            ..scope()
        };
        cache.bind(Some(next));
        assert!(tx.send(response("abc1235")).is_err());
        assert_eq!(cache.state(next, "abc1234", now), State::Unknown);
        assert!(!cache.request(scope(), "abc1234", now));
        assert!(!cache.busy());
    }
    #[test]
    fn mismatched_ids_invalid_files_disconnect_and_timeout_are_retryable_failures() {
        let now = Instant::now();
        let mut cache = Cache::default();
        cache.bind(Some(scope()));
        deliver(&mut cache, "abc1234", now, response("def5678"));
        assert_eq!(cache.state(scope(), "abc1234", now), State::Failed);
        let mut invalid = response("abc1235").unwrap();
        invalid["entries"] = json!([{"status":"M","path":"../private","added":1,"removed":0}]);
        deliver(&mut cache, "abc1235", now, Ok(invalid));
        assert_eq!(cache.state(scope(), "abc1235", now), State::Failed);
        cache.request(scope(), "abc1236", now);
        cache.poll(now, |_| {
            let (_, rx) = mpsc::channel();
            Ok(rx)
        });
        cache.poll(now, |_| panic!());
        assert_eq!(cache.state(scope(), "abc1236", now), State::Failed);
        cache.request(scope(), "abc1237", now);
        let (tx, rx) = mpsc::channel();
        let mut rx = Some(rx);
        cache.poll(now, |_| Ok(rx.take().unwrap()));
        cache.poll(now + Duration::from_secs(25), |_| panic!());
        assert_eq!(
            cache.state(scope(), "abc1237", now + Duration::from_secs(25)),
            State::Failed
        );
        assert!(tx.send(response("abc1237")).is_err());
    }
    #[test]
    fn explicit_resolution_requires_matching_request_and_legacy_errors_are_not_missing() {
        let now = Instant::now();
        let mut cache = Cache::default();
        cache.bind(Some(scope()));
        deliver(
            &mut cache,
            "abc1234",
            now,
            Err(GuestRpcError::Host("Commit not available.".into())),
        );
        assert_eq!(cache.state(scope(), "abc1234", now), State::Failed);
        deliver(
            &mut cache,
            "abc1235",
            now,
            Ok(json!({"resolved":true,"requested":"another","commit":null})),
        );
        assert_eq!(cache.state(scope(), "abc1235", now), State::Failed);
        let full = format!("abc1236{}", "0".repeat(33));
        deliver(
            &mut cache,
            "abc1236",
            now,
            Ok(json!({"resolved":true,"requested":"abc1236","commit":full})),
        );
        assert_eq!(cache.state(scope(), "abc1236", now), State::Found(full));
    }
    #[test]
    fn completed_lookup_cache_is_bounded_and_transport_start_failure_expires() {
        let now = Instant::now();
        let mut cache = Cache::default();
        cache.bind(Some(scope()));
        for n in 0..2001 {
            cache.remember(format!("a{n:06x}"), State::Found("a".repeat(40)), now);
        }
        assert_eq!(cache.entries.len(), 2000);
        assert_eq!(cache.state(scope(), "a000000", now), State::Unknown);
        cache.request(scope(), "abc1234", now);
        cache.poll(now, |_| Err("queue unavailable".into()));
        assert_eq!(cache.state(scope(), "abc1234", now), State::Failed);
        assert_eq!(
            cache.state(scope(), "abc1234", now + Duration::from_secs(10)),
            State::Unknown
        );
    }
}
