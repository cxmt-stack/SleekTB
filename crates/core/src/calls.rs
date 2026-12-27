//! A phone or app call announced by a notification: Phone Link, WhatsApp, Teams, Discord and the like.

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// Who is calling.
    pub who: String,
    pub video: bool,
}

/// Words that mean a call is coming in, lower case, in the languages Smooth speaks.
const RINGING: [&str; 26] = [
    "incoming call",
    "incoming voice call",
    "incoming video call",
    "is calling",
    "calling you",
    "wants to video chat",
    "appel entrant",
    "vous appelle",
    "eingehender anruf",
    "ruft an",
    "llamada entrante",
    "te está llamando",
    "chiamata in arrivo",
    "ti sta chiamando",
    "chamada recebida",
    "está ligando",
    "połączenie przychodzące",
    "dzwoni",
    "входящий вызов",
    "входящий звонок",
    "příchozí hovor",
    "gelen arama",
    "bejövő hívás",
    "cuộc gọi đến",
    "着信",
    "来电",
];

/// Whether a notification with this title and body announces a call, and from whom.
pub fn find(app: &str, title: &str, body: &str) -> Option<Call> {
    let (t, b) = (title.to_lowercase(), body.to_lowercase());
    let rings = |s: &str| RINGING.iter().any(|w| s.contains(w));
    let video = t.contains("video") || b.contains("video") || t.contains("vidéo");
    // A missed call is history, not something to answer.
    let missed = ["missed", "verpasst", "manqué", "perdida", "persa", "nieodebrane", "пропущен", "zmeškaný", "cevapsız", "nem fogadott", "nhỡ", "不在着信", "未接"];
    if missed.iter().any(|m| t.contains(m) || b.contains(m)) {
        return None;
    }
    let who = if rings(&t) {
        // "Incoming call" on top and the name below, or "Leo is calling" alone.
        let plain = strip(title);
        if plain.is_empty() || RINGING.iter().any(|w| plain.to_lowercase() == *w) {
            body.lines().next().unwrap_or("").trim().to_string()
        } else {
            plain
        }
    } else if rings(&b) {
        title.trim().to_string()
    } else {
        return None;
    };
    Some(Call { who: if who.is_empty() { app.to_string() } else { who }, video })
}

/// `Leo is calling…` → `Leo`.
fn strip(s: &str) -> String {
    let low = s.to_lowercase();
    for w in ["is calling", "calling you", "vous appelle", "ruft an", "te está llamando", "ti sta chiamando", "dzwoni"] {
        if let Some(i) = low.find(w) {
            if i > 0 {
                return s[..i].trim().trim_end_matches([':', '-', '–']).trim().to_string();
            }
        }
    }
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calls_are_told_apart() {
        let who = |a, t, b| find(a, t, b).map(|c| c.who);
        assert_eq!(who("Phone Link", "Incoming call", "Leo\n+44 7700 900123").as_deref(), Some("Leo"));
        assert_eq!(who("Snapchat", "Leo", "Calling you").as_deref(), Some("Leo"));
        assert_eq!(who("WhatsApp", "Maya is calling…", "").as_deref(), Some("Maya"));
        assert_eq!(who("Teams", "Eingehender Anruf", "Ola").as_deref(), Some("Ola"));
        assert!(find("WhatsApp", "Incoming video call", "Maya").unwrap().video);
        assert_eq!(find("Phone Link", "Missed call", "Leo"), None);
        assert_eq!(find("Messages", "Maya", "Are we still on for lunch?"), None);
        assert_eq!(who("Phone Link", "Incoming call", "").as_deref(), Some("Phone Link"));
    }
}
