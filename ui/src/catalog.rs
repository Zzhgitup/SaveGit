use savegit_model::{Entry, Game, Library};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Catalog {
    pub library: Library,
    by_id: HashMap<String, usize>,
    history: HashMap<String, Vec<usize>>,
}

#[derive(Default, Clone)]
pub struct Filter {
    pub query: String,
    pub game: String,
    pub status: String,
    pub kind: String,
    pub sort: String,
    pub pins: HashSet<String>,
}

impl Catalog {
    pub fn new(library: Library) -> Self {
        let by_id = library
            .games
            .iter()
            .enumerate()
            .map(|(i, g)| (g.id.clone(), i))
            .collect();
        let mut history = HashMap::<String, Vec<usize>>::new();
        for (i, s) in library.history.iter().enumerate() {
            history.entry(s.game_id.clone()).or_default().push(i);
        }
        Self {
            library,
            by_id,
            history,
        }
    }

    pub fn game(&self, id: &str) -> Option<&Game> {
        self.by_id.get(id).map(|&i| &self.library.games[i])
    }
    pub fn count(&self, id: &str) -> usize {
        self.history.get(id).map_or(0, Vec::len)
    }
    pub fn recent(&self, id: &str) -> Option<&Entry> {
        self.history
            .get(id)?
            .first()
            .map(|&i| &self.library.history[i])
    }
    pub fn pending(&self) -> usize {
        self.library.history.iter().filter(|s| !s.uploaded).count()
    }
    pub fn running(&self, g: &Game) -> bool {
        !g.exe.is_empty() && self.library.running.contains(&g.exe)
    }
    pub fn games(&self, filter: &Filter, stars_only: bool) -> Vec<&Game> {
        let q = filter.query.trim().to_lowercase();
        let mut games = self
            .library
            .games
            .iter()
            .filter(|g| {
                (!stars_only || g.star)
                    && g.name.to_lowercase().contains(&q)
                    && match filter.kind.as_str() {
                        "auto" => g.auto,
                        "unlinked" => g.dir.is_empty(),
                        "empty" => self.count(&g.id) == 0,
                        "manual" => !g.auto && !g.dir.is_empty(),
                        _ => true,
                    }
            })
            .collect::<Vec<_>>();
        match filter.sort.as_str() {
            "name" => games.sort_by_cached_key(|g| g.name.to_lowercase()),
            "count" => games.sort_by_key(|g| std::cmp::Reverse(self.count(&g.id))),
            "added" => games.reverse(),
            _ => games.sort_by_key(|g| self.history.get(&g.id).map_or(usize::MAX, |h| h[0])),
        }
        games
    }

    pub fn history(&self, filter: &Filter) -> Vec<&Entry> {
        let q = filter.query.trim().to_lowercase();
        self.library
            .history
            .iter()
            .filter(|s| {
                (filter.game.is_empty() || filter.game == s.game_id)
                    && (q.is_empty()
                        || s.note.to_lowercase().contains(&q)
                        || self
                            .game(&s.game_id)
                            .is_some_and(|g| g.name.to_lowercase().contains(&q)))
                    && match filter.status.as_str() {
                        "pinned" => filter.pins.contains(&s.id),
                        "pending" => !s.uploaded,
                        "uploaded" => s.uploaded,
                        _ => true,
                    }
            })
            .collect()
    }
}

pub fn bytes(size: u64) -> String {
    let mut value = size as f64;
    let mut unit = "B";
    for candidate in ["KB", "MB", "GB", "TB", "PB"] {
        if value < 1024. {
            break;
        }
        unit = candidate;
        value /= 1024.;
    }
    let number = format!("{value:.1}");
    format!("{} {unit}", number.trim_end_matches(".0"))
}

pub fn time(text: &str, full: bool) -> String {
    use js_sys::Date;
    if text.is_empty() {
        return "尚未备份".into();
    }
    let date = Date::new(&text.into());
    if date.get_time().is_nan() {
        return text.into();
    }
    let today = Date::new_0();
    let year = date.get_full_year();
    let month = date.get_month() + 1;
    let day = date.get_date();
    let clock = format!("{:02}:{:02}", date.get_hours(), date.get_minutes());
    if full {
        format!("{year}年{month}月{day}日 {clock}:{:02}", date.get_seconds())
    } else if year != today.get_full_year() {
        format!("{year}/{month:02}/{day:02} {clock}")
    } else if month == today.get_month() + 1 && day == today.get_date() {
        format!("今天 {clock}")
    } else {
        format!("{month}月{day}日 {clock}")
    }
}

#[test]
fn sensible_sizes() {
    assert_eq!(bytes(0), "0 B");
    assert_eq!(bytes(1024), "1 KB");
    assert_eq!(bytes(1536), "1.5 KB");
}
