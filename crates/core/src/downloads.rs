//! What is being downloaded: unfinished files of browsers and torrent programs, and Steam's own
//! account of each game it fetches.

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    /// The file or game, as it will be called.
    pub name: String,
    pub source: &'static str,
    pub done: u64,
    /// When the source says how big it is going to be.
    pub total: Option<u64>,
    /// Bytes a second.
    pub speed: u64,
}

/// A file that is still on its way: its final name and who is fetching it.
pub fn partial(file: &str) -> Option<(String, &'static str)> {
    let lower = file.to_lowercase();
    let kinds: [(&str, &str); 8] = [
        (".crdownload", "Browser"),
        (".part", "Browser"),
        (".partial", "Browser"),
        (".download", "Browser"),
        (".opdownload", "Browser"),
        (".!ut", "µTorrent"),
        (".!bt", "BitTorrent"),
        (".!qb", "qBittorrent"),
    ];
    for (ext, source) in kinds {
        if lower.ends_with(ext) {
            let name = &file[..file.len() - ext.len()];
            // Chrome first calls it "Unconfirmed 123456".
            let name = if name.starts_with("Unconfirmed ") { "Download" } else { name };
            return (!name.is_empty()).then(|| (name.to_string(), source));
        }
    }
    None
}

/// A game Steam is fetching, from its `appmanifest_*.acf`: name, bytes there, bytes in all.
pub fn steam(acf: &str) -> Option<(String, u64, u64)> {
    let field = |key: &str| {
        acf.lines().find_map(|l| {
            let mut parts = l.split('"').filter(|p| !p.trim().is_empty());
            (parts.next()? == key).then(|| parts.next().map(str::to_string)).flatten()
        })
    };
    let name = field("name")?;
    let done: u64 = field("BytesDownloaded")?.parse().ok()?;
    let total: u64 = field("BytesToDownload")?.parse().ok()?;
    (total > 0 && done < total).then_some((name, done, total))
}

/// How far all of it is, where that is known.
pub fn progress(list: &[Download]) -> Option<f32> {
    let known: Vec<_> = list.iter().filter_map(|d| Some((d.done, d.total?))).collect();
    let all: u64 = known.iter().map(|k| k.1).sum();
    (all > 0).then(|| known.iter().map(|k| k.0).sum::<u64>() as f32 / all as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unfinished_files() {
        assert_eq!(partial("setup.exe.crdownload"), Some(("setup.exe".into(), "Browser")));
        assert_eq!(partial("Movie.mkv.!ut"), Some(("Movie.mkv".into(), "µTorrent")));
        assert_eq!(partial("Unconfirmed 41734.crdownload").unwrap().0, "Download");
        assert_eq!(partial("photo.jpg"), None);
        assert_eq!(partial(".part"), None);
    }
    #[test]
    fn steam_games() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"name\"\t\t\"Dota 2\"\n\t\"StateFlags\"\t\t\"1026\"\n\t\"BytesToDownload\"\t\t\"2000\"\n\t\"BytesDownloaded\"\t\t\"500\"\n}";
        assert_eq!(steam(acf), Some(("Dota 2".into(), 500, 2000)));
        assert_eq!(steam(&acf.replace("\"500\"", "\"2000\"")), None, "finished");
        assert_eq!(steam("\"name\" \"x\""), None);
        let d = |done, total| Download { name: String::new(), source: "", done, total, speed: 0 };
        assert_eq!(progress(&[d(500, Some(2000)), d(9, None), d(500, Some(0))]), Some(0.5));
        assert_eq!(progress(&[d(9, None)]), None);
    }
}
