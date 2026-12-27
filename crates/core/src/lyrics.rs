//! Lyrics for what is playing, from LRCLIB (lrclib.net): free, without an account, most of them in time with the song.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    /// Lines with the millisecond they start at, when they come in time with the song.
    pub synced: Vec<(i64, String)>,
    /// Lines without times, when that is all there is.
    pub plain: Vec<String>,
    pub instrumental: bool,
}
impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.synced.is_empty() && self.plain.is_empty() && !self.instrumental
    }
}

/// `Song - Remastered 2011`, `Song (feat. X)` → `Song`: what a second search goes by.
pub fn plain_title(t: &str) -> String {
    let mut s = t.to_string();
    for sep in [" - ", " – ", " (", " ["] {
        if let Some(i) = s.find(sep) {
            let rest = s[i..].to_lowercase();
            let noise = ["remaster", "live", "feat", "ft.", "edit", "version", "mix", "mono", "stereo", "deluxe", "bonus", "acoustic", "explicit", "radio"];
            if noise.iter().any(|n| rest.contains(n)) {
                s.truncate(i);
            }
        }
    }
    s.trim().to_string()
}
/// Spotify gives every artist, separated by commas; LRCLIB knows the first.
pub fn first_artist(a: &str) -> &str {
    a.split([',', '&']).next().unwrap_or(a).trim()
}

/// The address to ask for one song.
pub fn url(title: &str, artist: &str, seconds: f64) -> String {
    let e = crate::search::encode;
    let mut u = format!("https://lrclib.net/api/get?track_name={}&artist_name={}", e(title), e(artist));
    if seconds > 1.0 {
        u += &format!("&duration={}", seconds.round() as i64);
    }
    u
}
/// The address of a search, when the exact song was not there.
pub fn search_url(title: &str, artist: &str) -> String {
    let e = crate::search::encode;
    format!("https://lrclib.net/api/search?track_name={}&artist_name={}", e(title), e(artist))
}

/// `[01:23.45] words` lines; more than one time can stand before the same words.
pub fn parse_lrc(text: &str) -> Vec<(i64, String)> {
    let mut out = vec![];
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = vec![];
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let t = &r[..end];
            let ms = t.split_once(':').and_then(|(m, s)| Some(m.trim().parse::<i64>().ok()? * 60_000 + (s.trim().parse::<f64>().ok()? * 1000.0).round() as i64));
            match ms {
                Some(ms) => times.push(ms),
                // `[ar: Artist]` and the like say something about the file, not the song.
                None => break,
            }
            rest = r[end + 1..].trim();
        }
        for t in times {
            out.push((t, rest.to_string()));
        }
    }
    out.sort_by_key(|l| l.0);
    out
}

/// What LRCLIB answered, for one song or the first good one of a search.
pub fn from_answer(json: &str) -> Option<Lyrics> {
    let v: Value = serde_json::from_str(json).ok()?;
    let one = |v: &Value| -> Option<Lyrics> {
        let l = Lyrics {
            synced: v["syncedLyrics"].as_str().map(parse_lrc).unwrap_or_default(),
            plain: v["plainLyrics"].as_str().map(|p| p.lines().map(|l| l.trim().to_string()).collect()).unwrap_or_default(),
            instrumental: v["instrumental"].as_bool().unwrap_or(false),
        };
        (!l.is_empty()).then_some(l)
    };
    match &v {
        Value::Array(a) => a.iter().filter_map(one).max_by_key(|l| !l.synced.is_empty()),
        _ => one(&v),
    }
}

/// The line being sung at `ms`, if one has started.
pub fn line_at(lines: &[(i64, String)], ms: i64) -> Option<usize> {
    lines.iter().rposition(|l| l.0 <= ms)
}
/// Milliseconds from `ms` until the next line starts.
pub fn until_next(lines: &[(i64, String)], ms: i64) -> Option<i64> {
    lines.iter().find(|l| l.0 > ms).map(|l| l.0 - ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lrc_lines() {
        let l = parse_lrc("[ar: Someone]\n[00:12.50] First line\n[00:15.00][01:02.00] Chorus\n[00:20.30]\nno time here");
        assert_eq!(l, vec![(12_500, "First line".into()), (15_000, "Chorus".into()), (20_300, String::new()), (62_000, "Chorus".into())]);
        assert_eq!(line_at(&l, 0), None);
        assert_eq!(line_at(&l, 14_999), Some(0));
        assert_eq!(line_at(&l, 15_000), Some(1));
        assert_eq!(until_next(&l, 16_000), Some(4_300));
        assert_eq!(until_next(&l, 70_000), None);
    }
    #[test]
    fn answers() {
        let one = r#"{"id":1,"trackName":"Song","instrumental":false,"plainLyrics":"a\nb","syncedLyrics":"[00:01.00] a\n[00:02.00] b"}"#;
        let l = from_answer(one).unwrap();
        assert_eq!((l.synced.len(), l.plain, l.instrumental), (2, vec!["a".to_string(), "b".to_string()], false));
        let search = r#"[{"plainLyrics":"x","syncedLyrics":null},{"plainLyrics":"y","syncedLyrics":"[00:03.00] y"}]"#;
        assert_eq!(from_answer(search).unwrap().synced, vec![(3_000, "y".into())]);
        assert!(from_answer(r#"{"instrumental":true,"plainLyrics":null,"syncedLyrics":null}"#).unwrap().instrumental);
        assert_eq!(from_answer(r#"{"code":404,"name":"TrackNotFound"}"#), None);
        assert_eq!(from_answer("[]"), None);
    }
    #[test]
    fn titles() {
        assert_eq!(plain_title("Heroes - 2017 Remaster"), "Heroes");
        assert_eq!(plain_title("Song (feat. Someone)"), "Song");
        assert_eq!(plain_title("Love (Is All You Need)"), "Love (Is All You Need)");
        assert_eq!(plain_title("Alive - Live at Wembley"), "Alive");
        assert_eq!(first_artist("Daft Punk, Pharrell Williams"), "Daft Punk");
        assert!(url("A b", "C", 201.6).ends_with("track_name=A%20b&artist_name=C&duration=202"));
    }
}
