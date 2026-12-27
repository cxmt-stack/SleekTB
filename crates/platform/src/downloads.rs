//! Watches where downloads land: the Downloads folder for unfinished files, Steam's libraries for games it fetches.
//! Sleeps until one of those folders changes; only while something is on its way does it look every second.
use crate::Post;
use smooth_core::downloads::{self, Download};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::FOLDERID_Downloads;

fn look(downloads: &Option<PathBuf>, steam: &[PathBuf]) -> Vec<(String, &'static str, u64, Option<u64>)> {
    let mut out = vec![];
    if let Some(d) = downloads {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some((n, source)) = downloads::partial(&name) {
                // A folder that is a torrent on its way, or a file.
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                out.push((n, source, size, None));
            }
        }
    }
    for s in steam {
        for e in std::fs::read_dir(s).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("appmanifest_") && name.ends_with(".acf") {
                if let Some((n, done, total)) = std::fs::read_to_string(e.path()).ok().and_then(|t| downloads::steam(&t)) {
                    out.push((n, "Steam", done, Some(total)));
                }
            }
        }
    }
    out
}

pub fn watch(post: Post<Vec<Download>>) {
    crate::util::thread("downloads", move || unsafe {
        let dl = crate::apps::known_dir(&FOLDERID_Downloads);
        let steam = crate::apps::steam_dirs();
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let handles: Vec<HANDLE> = dl.iter().chain(steam.iter()).filter_map(|d| FindFirstChangeNotificationW(&HSTRING::from(d.as_os_str()), false, filter).ok()).filter(|h| !h.is_invalid()).collect();
        if handles.is_empty() {
            return;
        }
        let mut seen: HashMap<String, (u64, Instant, u64)> = HashMap::new();
        let mut last: Vec<Download> = vec![];
        loop {
            let now = Instant::now();
            let list: Vec<Download> = look(&dl, &steam)
                .into_iter()
                .map(|(name, source, done, total)| {
                    let speed = match seen.get(&name) {
                        Some((b, t, s)) if done != *b => {
                            let dt = (now - *t).as_secs_f64().max(0.2);
                            // Smoothed, so that it does not jump with every write.
                            ((done.saturating_sub(*b) as f64 / dt) as u64 + s) / 2
                        }
                        Some((_, _, s)) => *s,
                        None => 0,
                    };
                    seen.insert(name.clone(), (done, now, speed));
                    Download { name, source, done, total, speed }
                })
                .collect();
            seen.retain(|k, _| list.iter().any(|d| d.name == *k));
            if list != last {
                post(list.clone());
                last = list;
            }
            let wait = if last.is_empty() { INFINITE } else { 1000 };
            let r = WaitForMultipleObjects(&handles, false, wait);
            let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            if i < handles.len() {
                let _ = FindNextChangeNotification(handles[i]);
                // A burst of writes is one change.
                std::thread::sleep(std::time::Duration::from_millis(250));
                for h in &handles {
                    if WaitForSingleObject(*h, 0) == WAIT_OBJECT_0 {
                        let _ = FindNextChangeNotification(*h);
                    }
                }
            } else if r != WAIT_TIMEOUT {
                return;
            }
        }
    });
}
