use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Only a previously observed, continuously stopped process can trigger a backup.
#[derive(Default)]
pub(crate) struct Tracker(HashMap<String, Option<Instant>>);

impl Tracker {
    pub fn update(&mut self, now: Instant, watched: &[&str], running: &[String]) -> Vec<String> {
        self.0.retain(|path, _| watched.contains(&path.as_str()));
        for path in running {
            if watched.contains(&path.as_str()) {
                self.0.insert(path.clone(), None);
            }
        }
        let mut exited = Vec::new();
        self.0.retain(|path, last| {
            if running.contains(path) {
                return true;
            }
            let stopped = *last.get_or_insert(now);
            if now.duration_since(stopped) < Duration::from_secs(5) {
                return true;
            }
            exited.push(path.clone());
            false
        });
        exited
    }
}

#[test]
fn exit_fires_once_after_grace_period_and_forgets_removed_games() {
    let mut tracker = Tracker::default();
    let start = Instant::now();
    let mut tick = |seconds, watched: &[&str], running: &[&str]| {
        let running = running.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        tracker.update(start + Duration::from_secs(seconds), watched, &running)
    };
    assert!(tick(0, &["a"], &[]).is_empty());
    assert!(tick(10, &["a", "b", "c"], &["a", "b", "c"]).is_empty());
    assert!(tick(12, &["a", "b"], &[]).is_empty());
    assert!(tick(16, &["a", "b"], &["a"]).is_empty());
    assert_eq!(tick(17, &["a", "b"], &[]), ["b"]);
    assert_eq!(tick(22, &["a", "b"], &[]), ["a"]);
    assert!(tick(30, &["a", "b"], &[]).is_empty());
}
