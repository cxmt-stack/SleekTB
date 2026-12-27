//! Email over IMAP: which server an address belongs to, and what the server answers.
//! Only reading: the inbox is examined, never changed, and nothing is marked as read.

/// Where an address fetches its mail, and where it is read in a browser.
pub fn server(address: &str) -> (String, &'static str) {
    let domain = address.rsplit('@').next().unwrap_or("").to_lowercase();
    let known: &[(&[&str], &str, &str)] = &[
        (&["gmail.com", "googlemail.com"], "imap.gmail.com", "https://mail.google.com/"),
        (&["icloud.com", "me.com", "mac.com"], "imap.mail.me.com", "https://www.icloud.com/mail"),
        (&["outlook.com", "hotmail.com", "live.com", "msn.com"], "outlook.office365.com", "https://outlook.live.com/mail/"),
        (&["aol.com"], "imap.aol.com", "https://mail.aol.com/"),
        (&["orange.fr", "wanadoo.fr"], "imap.orange.fr", "https://messagerie.orange.fr/"),
        (&["free.fr"], "imap.free.fr", "https://webmail.free.fr/"),
        (&["gmx.net", "gmx.de", "gmx.com"], "imap.gmx.net", "https://www.gmx.net/"),
        (&["web.de"], "imap.web.de", "https://web.de/"),
        (&["zoho.com"], "imap.zoho.com", "https://mail.zoho.com/"),
        (&["yandex.com", "yandex.ru"], "imap.yandex.com", "https://mail.yandex.com/"),
        (&["seznam.cz"], "imap.seznam.cz", "https://email.seznam.cz/"),
        (&["wp.pl"], "imap.wp.pl", "https://poczta.wp.pl/"),
        (&["onet.pl"], "imap.poczta.onet.pl", "https://poczta.onet.pl/"),
    ];
    for (domains, host, web) in known {
        if domains.contains(&domain.as_str()) {
            return (host.to_string(), web);
        }
    }
    if domain.starts_with("yahoo.") || domain.starts_with("ymail.") {
        return ("imap.mail.yahoo.com".into(), "https://mail.yahoo.com/");
    }
    (format!("imap.{domain}"), "")
}

/// Whether it looks like an address at all.
pub fn valid(address: &str) -> bool {
    let mut it = address.split('@');
    matches!((it.next(), it.next(), it.next()), (Some(u), Some(d), None) if !u.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.') && !address.contains(char::is_whitespace))
}

/// A string as IMAP wants it in a command.
pub fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The numbers in `* SEARCH 4 8 15`.
pub fn found(lines: &[String]) -> Vec<u32> {
    lines.iter().filter_map(|l| l.strip_prefix("* SEARCH")).flat_map(|r| r.split_whitespace().filter_map(|n| n.parse().ok())).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mail {
    pub uid: u32,
    /// The name of who sent it, or else the address.
    pub from: String,
    pub subject: String,
    /// The `Date` header, as written.
    pub date: String,
}

/// The messages in the answer to `FETCH … (UID BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)])`.
pub fn fetched(lines: &[String]) -> Vec<Mail> {
    let mut out = vec![];
    let mut cur: Option<Mail> = None;
    let mut field = String::new();
    let mut value = String::new();
    let finish = |m: &mut Mail, f: &str, v: &str| match f {
        "from" => m.from = sender(&words(v)),
        "subject" => m.subject = words(v),
        "date" => m.date = v.trim().to_string(),
        _ => {}
    };
    for l in lines {
        if l.starts_with("* ") && l.contains(" FETCH ") {
            if let Some(mut m) = cur.take() {
                finish(&mut m, &field, &value);
                out.push(m);
            }
            let uid = l.split("UID ").nth(1).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok()).unwrap_or(0);
            cur = Some(Mail { uid, ..Default::default() });
            field.clear();
            value.clear();
            continue;
        }
        let Some(m) = cur.as_mut() else { continue };
        if l.starts_with([' ', '\t']) {
            value.push(' ');
            value.push_str(l.trim());
        } else if let Some((f, v)) = l.split_once(':') {
            finish(m, &field, &value);
            field = f.trim().to_lowercase();
            value = v.trim().to_string();
        } else if l.trim() == ")" || l.trim().is_empty() {
            finish(m, &field, &value);
            field.clear();
            value.clear();
        }
    }
    if let Some(mut m) = cur {
        finish(&mut m, &field, &value);
        out.push(m);
    }
    out.retain(|m| m.uid != 0);
    out
}

/// `"Maya Berg" <maya@example.com>` → `Maya Berg`.
fn sender(v: &str) -> String {
    let v = v.trim();
    match v.find('<') {
        Some(0) => v.trim_matches(['<', '>']).to_string(),
        Some(i) => v[..i].trim().trim_matches('"').trim().to_string(),
        None => v.to_string(),
    }
}

/// A header with encoded words in it (RFC 2047): `=?UTF-8?B?…?=` and `=?ISO-8859-1?Q?…?=`.
pub fn words(v: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    let mut last_encoded = false;
    while let Some(i) = rest.find("=?") {
        let (before, from) = rest.split_at(i);
        let parts: Vec<&str> = from[2..].splitn(3, '?').collect();
        let end = parts.get(2).and_then(|p| p.find("?="));
        let (Some(end), &[charset, enc, _]) = (end, parts.as_slice()) else {
            out += before;
            out += "=?";
            rest = &from[2..];
            last_encoded = false;
            continue;
        };
        let text = &parts[2][..end];
        // Spaces between two encoded words are not part of the text.
        if !(last_encoded && before.trim().is_empty()) {
            out += before;
        }
        let bytes = match enc.to_ascii_uppercase().as_str() {
            "B" => base64(text),
            "Q" => q(text),
            _ => text.as_bytes().to_vec(),
        };
        out += &decode(&bytes, charset);
        last_encoded = true;
        let used = 2 + charset.len() + 1 + enc.len() + 1 + end + 2;
        rest = &from[used..];
    }
    out += rest;
    out.trim().to_string()
}

fn decode(b: &[u8], charset: &str) -> String {
    let cs = charset.to_lowercase();
    if cs.contains("8859-1") || cs.contains("latin1") || cs.contains("1252") {
        b.iter().map(|&c| c as char).collect()
    } else {
        String::from_utf8_lossy(b).into_owned()
    }
}

fn q(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'_' => out.push(b' '),
            b'=' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'=');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

pub fn base64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    };
    let mut out = vec![];
    let (mut acc, mut bits) = (0u32, 0);
    for v in s.bytes().filter_map(val) {
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// `Wed, 23 Dec 2026 12:38:00 +0100` in seconds since 1970, UTC.
pub fn when(date: &str) -> Option<i64> {
    let d = date.split_once(',').map_or(date, |x| x.1);
    let mut it = d.split_whitespace();
    let day: i64 = it.next()?.parse().ok()?;
    let mon = it.next()?.to_lowercase();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| mon.starts_with(x))? as i64 + 1;
    let mut y: i64 = it.next()?.parse().ok()?;
    if y < 100 {
        y += if y < 50 { 2000 } else { 1900 };
    }
    let t: Vec<i64> = it.next()?.split(':').map(|x| x.parse().unwrap_or(0)).collect();
    let (hh, mm, ss) = (*t.first()?, *t.get(1).unwrap_or(&0), *t.get(2).unwrap_or(&0));
    let zone = it.next().unwrap_or("+0000");
    let off = match zone.as_bytes().first() {
        Some(b'+') | Some(b'-') if zone.len() >= 5 => {
            let n: i64 = zone[1..5].parse().ok()?;
            (n / 100 * 60 + n % 100) * 60 * if zone.starts_with('-') { -1 } else { 1 }
        }
        _ => 0,
    };
    // Days from 1970, after Howard Hinnant.
    let (yy, mo) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mo + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60 + ss - off)
}

/// What a server said when it would not let us in, in words a person can act on.
pub fn refusal(line: &str) -> &'static str {
    let l = line.to_lowercase();
    if l.contains("application-specific") || l.contains("app password") || l.contains("web login required") {
        "This account needs an app password"
    } else if l.contains("authenticationfailed") || l.contains("invalid credentials") || l.contains("login failed") || l.contains("authenticate") {
        "The address or the app password is wrong"
    } else {
        "The server did not let us in"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lines(s: &str) -> Vec<String> {
        s.lines().map(str::to_string).collect()
    }
    #[test]
    fn servers() {
        assert_eq!(server("ada@Gmail.com").0, "imap.gmail.com");
        assert_eq!(server("ada@icloud.com").0, "imap.mail.me.com");
        assert_eq!(server("ada@yahoo.co.uk").0, "imap.mail.yahoo.com");
        assert_eq!(server("ada@orange.fr").0, "imap.orange.fr");
        assert_eq!(server("ada@example.org"), ("imap.example.org".into(), ""));
        assert!(valid("ada@example.org"));
        for bad in ["ada", "ada@", "@x.org", "a@b", "a b@c.org", "a@b@c.org", "a@.org"] {
            assert!(!valid(bad), "{bad}");
        }
        assert_eq!(quote(r#"pa"ss\"#), r#""pa\"ss\\""#);
    }
    #[test]
    fn answers() {
        assert_eq!(found(&lines("* SEARCH 4 8 15\r\na3 OK SEARCH completed")), vec![4, 8, 15]);
        assert_eq!(found(&lines("* SEARCH\na3 OK")), Vec::<u32>::new());
        let f = fetched(&lines(
            "* 4 FETCH (UID 101 BODY[HEADER.FIELDS (FROM SUBJECT DATE)] {120}\n\
             From: \"Maya Berg\" <maya@example.com>\n\
             Subject: =?UTF-8?B?VGFibGUgZm9yIHNpeA==?=\n\
             \x20=?UTF-8?Q?_near_the_window_=E2=98=95?=\n\
             Date: Wed, 23 Dec 2026 12:38:00 +0100\n\
             \n\
             )\n\
             * 8 FETCH (UID 102 BODY[HEADER.FIELDS (FROM SUBJECT DATE)] {60}\n\
             From: <news@example.com>\n\
             Subject: Plain one\n\
             \n\
             )\n\
             a4 OK FETCH completed",
        ));
        assert_eq!(f.len(), 2);
        assert_eq!(f[0], Mail { uid: 101, from: "Maya Berg".into(), subject: "Table for six near the window ☕".into(), date: "Wed, 23 Dec 2026 12:38:00 +0100".into() });
        assert_eq!((f[1].uid, f[1].from.as_str(), f[1].subject.as_str()), (102, "news@example.com", "Plain one"));
    }
    #[test]
    fn dates() {
        assert_eq!(when("Thu, 01 Jan 1970 00:00:00 +0000"), Some(0));
        assert_eq!(when("Wed, 23 Dec 2026 12:38:00 +0100"), Some(1_798_025_880));
        assert_eq!(when("23 Dec 2026 11:38 GMT"), Some(1_798_025_880));
        assert_eq!(when("Tue, 1 Mar 2024 08:00:00 -0500 (EST)"), Some(1_709_298_000));
        assert_eq!(when("nonsense"), None);
    }
    #[test]
    fn encoded_words() {
        assert_eq!(words("=?ISO-8859-1?Q?Caf=E9?= ouvert"), "Café ouvert");
        assert_eq!(words("=?utf-8?b?w6k=?= =?utf-8?b?w6k=?="), "éé");
        assert_eq!(words("no =? here"), "no =? here");
        assert_eq!(base64("aGVsbG8="), b"hello");
        assert_eq!(refusal("a1 NO [AUTHENTICATIONFAILED] Invalid credentials"), "The address or the app password is wrong");
        assert_eq!(refusal("a1 NO [ALERT] Application-specific password required"), "This account needs an app password");
    }
}
