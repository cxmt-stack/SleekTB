//! Picking up where you left off: which apps were open, and whether to offer them again.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Ids of the apps that had windows, in the order of the bar.
    pub apps: Vec<String>,
    /// When it was written down, in seconds since 1970.
    pub at: i64,
    /// Where the first window of each app was: left, top, width, height, as seen on the desktop.
    pub places: std::collections::BTreeMap<String, [i32; 4]>,
}

/// At most this many apps are opened again.
pub const MOST: usize = 12;
/// Fewer hours than this and it is the same sitting, not the next morning.
pub const AWAY_HOURS: i64 = 4;

impl Session {
    /// Notes what is open now. An empty desktop is not written over what was there before:
    /// closing everything before shutting down is no reason to forget.
    pub fn record(&mut self, open: impl IntoIterator<Item = String>, utc: i64) {
        let mut apps: Vec<String> = vec![];
        for a in open {
            if !apps.contains(&a) && apps.len() < MOST {
                apps.push(a);
            }
        }
        if !apps.is_empty() {
            self.apps = apps;
            self.at = utc;
        }
    }

    /// The apps of last time that are not open now, whenever it is asked for.
    pub fn missing(&self, running: &[String]) -> Vec<String> {
        self.apps.iter().filter(|a| !running.contains(a)).cloned().collect()
    }

    /// What to offer when Smooth starts at `utc` with `running` already open: the apps of last time that
    /// are not, if it has been a while.
    pub fn offer(&self, utc: i64, running: &[String]) -> Vec<String> {
        if self.at == 0 || utc - self.at < AWAY_HOURS * 3600 {
            return vec![];
        }
        let v: Vec<String> = self.apps.iter().filter(|a| !running.contains(a)).cloned().collect();
        // One app is not a desktop worth asking about.
        if v.len() < 2 {
            vec![]
        } else {
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    #[test]
    fn the_next_morning() {
        let mut k = Session::default();
        assert!(k.offer(100_000, &[]).is_empty());
        k.record(s(&["code", "chrome", "code", "blender"]), 1000);
        assert_eq!(k.apps, s(&["code", "chrome", "blender"]));
        k.record(vec![], 5000);
        assert_eq!(k.at, 1000, "an empty desktop forgets nothing");
        assert!(k.offer(1000 + 3600, &[]).is_empty(), "same sitting");
        let later = 1000 + AWAY_HOURS * 3600;
        assert_eq!(k.offer(later, &s(&["chrome"])), s(&["code", "blender"]));
        assert!(k.offer(later, &s(&["chrome", "code"])).is_empty(), "one is not worth asking");
        assert_eq!(k.missing(&s(&["chrome"])), s(&["code", "blender"]));
        k.record((0..30).map(|i| i.to_string()), 9);
        assert_eq!(k.apps.len(), MOST);
    }
}
