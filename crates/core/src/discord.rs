//! Talking to the Discord app on this PC, through the pipe it opens for programs (its "RPC"):
//! frames, the commands we send, and what its answers mean. Only voice: mute, deafen, the call.
use serde_json::{json, Value};

/// What a frame is.
pub const HANDSHAKE: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;

/// Asked for once: reading and changing voice settings, and leaving a call.
pub const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];
/// Must also be in the app's list of redirects on discord.com/developers.
pub const REDIRECT: &str = "http://localhost";

pub fn frame(op: u32, body: &Value) -> Vec<u8> {
    let b = body.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + b.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend(b);
    out
}
/// A whole frame from the start of `buf`: its kind, its body, and how many bytes it took.
pub fn unframe(buf: &[u8]) -> Option<(u32, Value, usize)> {
    if buf.len() < 8 {
        return None;
    }
    let op = u32::from_le_bytes(buf[0..4].try_into().ok()?);
    let n = u32::from_le_bytes(buf[4..8].try_into().ok()?) as usize;
    if buf.len() < 8 + n {
        return None;
    }
    Some((op, serde_json::from_slice(&buf[8..8 + n]).unwrap_or(Value::Null), 8 + n))
}

pub fn handshake(client: &str) -> Vec<u8> {
    frame(HANDSHAKE, &json!({ "v": 1, "client_id": client }))
}
pub fn command(cmd: &str, args: Value, nonce: u64) -> Vec<u8> {
    frame(FRAME, &json!({ "cmd": cmd, "args": args, "nonce": nonce.to_string() }))
}
pub fn subscribe(evt: &str, nonce: u64) -> Vec<u8> {
    frame(FRAME, &json!({ "cmd": "SUBSCRIBE", "evt": evt, "args": {}, "nonce": nonce.to_string() }))
}
pub fn authorize(client: &str, nonce: u64) -> Vec<u8> {
    command("AUTHORIZE", json!({ "client_id": client, "scopes": SCOPES }), nonce)
}
pub fn authenticate(token: &str, nonce: u64) -> Vec<u8> {
    command("AUTHENTICATE", json!({ "access_token": token }), nonce)
}
pub fn mute(on: bool, nonce: u64) -> Vec<u8> {
    command("SET_VOICE_SETTINGS", json!({ "mute": on }), nonce)
}
pub fn deafen(on: bool, nonce: u64) -> Vec<u8> {
    command("SET_VOICE_SETTINGS", json!({ "deaf": on }), nonce)
}
/// Which microphone Discord listens to, by the id it gave the device.
pub fn input(device: &str, nonce: u64) -> Vec<u8> {
    command("SET_VOICE_SETTINGS", json!({ "input": { "device_id": device } }), nonce)
}
/// Where Discord plays the call.
pub fn output(device: &str, nonce: u64) -> Vec<u8> {
    command("SET_VOICE_SETTINGS", json!({ "output": { "device_id": device } }), nonce)
}
pub fn hang_up(nonce: u64) -> Vec<u8> {
    command("SELECT_VOICE_CHANNEL", json!({ "channel_id": Value::Null }), nonce)
}

/// The devices Discord can use for one direction, and the one it uses: id and name of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    pub chosen: String,
    pub all: Vec<(String, String)>,
}
fn devices(v: &Value) -> Devices {
    let all = v["available_devices"].as_array().map_or(vec![], |a| a.iter().filter_map(|d| Some((d["id"].as_str()?.to_string(), d["name"].as_str().unwrap_or("").to_string()))).collect());
    Devices { chosen: v["device_id"].as_str().unwrap_or("").to_string(), all }
}

/// What an answer or event from Discord means to us.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Ready,
    /// The user said yes in Discord; this code is exchanged for a token.
    Code(String),
    Authenticated,
    /// The token is no good any more, or the user said no.
    Refused(String),
    Voice {
        mute: bool,
        deaf: bool,
        input: Devices,
        output: Devices,
    },
    /// The call that the user is in, by name; `None` when in none.
    Channel(Option<String>),
    Other,
}

pub fn heard(v: &Value) -> Heard {
    let cmd = v["cmd"].as_str().unwrap_or("");
    let evt = v["evt"].as_str().unwrap_or("");
    let d = &v["data"];
    if evt == "ERROR" {
        let msg = d["message"].as_str().unwrap_or("").to_string();
        return match cmd {
            "AUTHORIZE" | "AUTHENTICATE" => Heard::Refused(msg),
            _ => Heard::Other,
        };
    }
    match (cmd, evt) {
        ("DISPATCH", "READY") => Heard::Ready,
        ("AUTHORIZE", _) => d["code"].as_str().map_or(Heard::Other, |c| Heard::Code(c.into())),
        ("AUTHENTICATE", _) => Heard::Authenticated,
        ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => {
            Heard::Voice { mute: d["mute"].as_bool().unwrap_or(false), deaf: d["deaf"].as_bool().unwrap_or(false), input: devices(&d["input"]), output: devices(&d["output"]) }
        }
        ("GET_SELECTED_VOICE_CHANNEL", _) => Heard::Channel(if d.is_null() { None } else { Some(d["name"].as_str().unwrap_or("").to_string()) }),
        ("DISPATCH", "VOICE_CHANNEL_SELECT") => {
            // Only the id comes with it; the name is asked for again.
            if d["channel_id"].is_null() {
                Heard::Channel(None)
            } else {
                Heard::Other
            }
        }
        _ => Heard::Other,
    }
}

/// The tokens Discord gave back for the code, from its JSON answer: access, refresh, seconds valid.
pub fn tokens(answer: &str) -> Option<(String, String, i64)> {
    let v: Value = serde_json::from_str(answer).ok()?;
    Some((v["access_token"].as_str()?.into(), v["refresh_token"].as_str().unwrap_or("").into(), v["expires_in"].as_i64().unwrap_or(604800)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_go_both_ways() {
        let f = handshake("123");
        assert_eq!(&f[0..4], &[0, 0, 0, 0]);
        let (op, v, used) = unframe(&f).unwrap();
        assert_eq!((op, v["client_id"].as_str(), used), (HANDSHAKE, Some("123"), f.len()));
        assert_eq!(unframe(&f[..f.len() - 1]), None, "not all there yet");
        let two = [mute(true, 7), deafen(false, 8)].concat();
        let (_, a, n) = unframe(&two).unwrap();
        assert_eq!((a["cmd"].as_str(), a["args"]["mute"].as_bool(), a["nonce"].as_str()), (Some("SET_VOICE_SETTINGS"), Some(true), Some("7")));
        assert_eq!(unframe(&two[n..]).unwrap().1["args"]["deaf"], json!(false));
        assert_eq!(unframe(&hang_up(1)).unwrap().1["args"]["channel_id"], Value::Null);
    }
    #[test]
    fn answers_mean_things() {
        assert_eq!(heard(&json!({"cmd": "DISPATCH", "evt": "READY", "data": {}})), Heard::Ready);
        assert_eq!(heard(&json!({"cmd": "AUTHORIZE", "data": {"code": "abc"}})), Heard::Code("abc".into()));
        assert_eq!(heard(&json!({"cmd": "AUTHORIZE", "evt": "ERROR", "data": {"code": 5000, "message": "OAuth2 Error: access_denied"}})), Heard::Refused("OAuth2 Error: access_denied".into()));
        assert_eq!(
            heard(&json!({"cmd": "DISPATCH", "evt": "VOICE_SETTINGS_UPDATE", "data": {"mute": true, "deaf": false}})),
            Heard::Voice { mute: true, deaf: false, input: Devices::default(), output: Devices::default() }
        );
        let with = json!({"cmd": "GET_VOICE_SETTINGS", "data": {"mute": false, "deaf": false,
            "input": {"device_id": "default", "volume": 100, "available_devices": [{"id": "default", "name": "Default"}, {"id": "{0.0.1}", "name": "Microphone (Yeti)"}]},
            "output": {"device_id": "{0.0.0}", "available_devices": [{"id": "{0.0.0}", "name": "Headphones"}]}}});
        let Heard::Voice { input: i, output: o, .. } = heard(&with) else { panic!() };
        assert_eq!((i.chosen.as_str(), i.all.len(), i.all[1].1.as_str()), ("default", 2, "Microphone (Yeti)"));
        assert_eq!(o.all, vec![("{0.0.0}".to_string(), "Headphones".to_string())]);
        assert_eq!(unframe(&input("{0.0.1}", 3)).unwrap().1["args"]["input"]["device_id"], json!("{0.0.1}"));
        assert_eq!(heard(&json!({"cmd": "GET_SELECTED_VOICE_CHANNEL", "data": {"name": "General", "id": "1"}})), Heard::Channel(Some("General".into())));
        assert_eq!(heard(&json!({"cmd": "GET_SELECTED_VOICE_CHANNEL", "data": null})), Heard::Channel(None));
        assert_eq!(heard(&json!({"cmd": "DISPATCH", "evt": "VOICE_CHANNEL_SELECT", "data": {"channel_id": null}})), Heard::Channel(None));
        assert_eq!(heard(&json!({"cmd": "SET_VOICE_SETTINGS", "evt": "ERROR", "data": {}})), Heard::Other);
        assert_eq!(tokens(r#"{"access_token":"a","refresh_token":"r","expires_in":60}"#), Some(("a".into(), "r".into(), 60)));
        assert_eq!(tokens(r#"{"error":"invalid_grant"}"#), None);
    }
}
