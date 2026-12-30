//! The Discord app on this PC, through its pipe for programs: whether you are in a call, and Discord's own
//! mute, deafen and hang-up. Signing in needs an application of the user's own on discord.com/developers;
//! its secret and the tokens Discord gives back stay in the Windows vault.
use crate::Post;
use smooth_core::discord::{self as d, Heard};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

const SECRET: &str = "discord/secret";
const TOKEN: &str = "discord/token";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    /// Discord is running and answered.
    pub connected: bool,
    pub signed_in: bool,
    /// The call you are in, by name.
    pub channel: Option<String>,
    pub mute: bool,
    pub deaf: bool,
    /// Microphones and speakers as Discord knows them, and the ones it uses.
    pub input: d::Devices,
    pub output: d::Devices,
    /// What went wrong last, in words for the settings.
    pub trouble: Option<&'static str>,
}

pub enum Cmd {
    /// Look for Discord, and sign in if a token is kept.
    Connect,
    /// The app to sign in with; its secret goes into the vault.
    App(String, Option<String>),
    /// Ask in Discord for permission, now.
    SignIn,
    SignOut,
    Mute(bool),
    Deafen(bool),
    /// The device Discord listens to, or plays to, by its id.
    Input(String),
    Output(String),
    HangUp,
}

/// A way to the thread that wakes it up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Cmd>,
    wake: isize,
}
// SAFETY: the event handle is only signalled, which is allowed from any thread.
unsafe impl Send for Link {}
impl Link {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
        unsafe {
            let _ = SetEvent(HANDLE(self.wake as _));
        }
    }
}

/// Whether the app's secret is in the vault.
pub fn has_secret() -> bool {
    crate::vault::read(SECRET).is_some()
}

struct Pipe {
    h: HANDLE,
    /// Boxed: Windows writes to it while a read is pending, so it must not move with the pipe.
    read: Box<OVERLAPPED>,
    write_event: HANDLE,
    chunk: Box<[u8; 16384]>,
    buf: Vec<u8>,
    /// A read was started and Windows has not finished it yet.
    pending: bool,
}
impl Pipe {
    fn open(read_event: HANDLE) -> Option<Pipe> {
        unsafe {
            let write_event = CreateEventW(None, true, false, None).ok()?;
            for i in 0..10 {
                let name = HSTRING::from(format!(r"\\.\pipe\discord-ipc-{i}"));
                if let Ok(h) = CreateFileW(&name, (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None) {
                    let mut p = Pipe { h, read: Box::new(OVERLAPPED { hEvent: read_event, ..Default::default() }), write_event, chunk: Box::new([0; 16384]), buf: vec![], pending: false };
                    p.arm();
                    return Some(p);
                }
            }
            let _ = CloseHandle(write_event);
            None
        }
    }
    fn arm(&mut self) {
        unsafe {
            let _ = ResetEvent(self.read.hEvent);
            // A read that fails at once (Discord closed the pipe) still wakes the loop, which then lets the pipe go.
            let r = ReadFile(self.h, Some(&mut self.chunk[..]), None, Some(&mut *self.read));
            // Started, or done at once (then the event is set too).
            self.pending = r.is_ok() || GetLastError() == ERROR_IO_PENDING;
            if !self.pending {
                let _ = SetEvent(self.read.hEvent);
            }
        }
    }
    /// What has arrived since the last look; `None` when the pipe broke.
    fn take(&mut self) -> Option<()> {
        unsafe {
            if !self.pending {
                return None;
            }
            self.pending = false;
            let mut n = 0;
            GetOverlappedResult(self.h, &*self.read, &mut n, false).ok()?;
            if n == 0 {
                return None;
            }
            self.buf.extend_from_slice(&self.chunk[..n as usize]);
            self.arm();
            Some(())
        }
    }
    fn send(&self, bytes: &[u8]) -> bool {
        unsafe {
            let mut o = OVERLAPPED { hEvent: self.write_event, ..Default::default() };
            let _ = ResetEvent(self.write_event);
            let r = WriteFile(self.h, Some(bytes), None, Some(&mut o));
            if r.is_err() && GetLastError() != ERROR_IO_PENDING {
                return false;
            }
            let mut n = 0;
            // `o` lives on this stack: the write must be over, or cancelled and over, before it goes.
            if WaitForSingleObject(self.write_event, 3000) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.h, Some(&o));
            }
            GetOverlappedResult(self.h, &o, &mut n, true).is_ok()
        }
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            // The pending read writes into `read` and `chunk`; wait until it is cancelled before they go.
            if self.pending {
                let _ = CancelIoEx(self.h, Some(&*self.read));
                let mut n = 0;
                let _ = GetOverlappedResult(self.h, &*self.read, &mut n, true);
            }
            let _ = CloseHandle(self.h);
            let _ = CloseHandle(self.write_event);
        }
    }
}

/// The token kept from last time, refreshed when it ran out.
fn token(client: &str) -> Option<String> {
    let kept = crate::vault::read(TOKEN)?;
    let mut it = kept.splitn(3, '\n');
    let (access, refresh, until) = (it.next()?.to_string(), it.next().unwrap_or("").to_string(), it.next().and_then(|t| t.parse::<i64>().ok()).unwrap_or(0));
    if crate::util::now() < until - 3600 {
        return Some(access);
    }
    let secret = crate::vault::read(SECRET)?;
    let (_, answer) =
        crate::web::post_form("https://discord.com/api/oauth2/token", &[("client_id", client), ("client_secret", &secret), ("grant_type", "refresh_token"), ("refresh_token", &refresh)]).ok()?;
    keep_tokens(&answer)
}
fn keep_tokens(answer: &str) -> Option<String> {
    let (access, refresh, secs) = d::tokens(answer)?;
    crate::vault::keep(TOKEN, "discord", &format!("{access}\n{refresh}\n{}", crate::util::now() + secs));
    Some(access)
}
fn exchange(client: &str, code: &str) -> std::result::Result<String, &'static str> {
    let secret = crate::vault::read(SECRET).ok_or("Paste the client secret of your app first")?;
    let (_, answer) = crate::web::post_form(
        "https://discord.com/api/oauth2/token",
        &[("client_id", client), ("client_secret", &secret), ("grant_type", "authorization_code"), ("code", code), ("redirect_uri", d::REDIRECT)],
    )
    .map_err(|_| "Discord could not be reached")?;
    keep_tokens(&answer).ok_or(if answer.contains("redirect_uri") { "Add http://localhost to the redirects of your app" } else { "Discord did not accept the client secret" })
}

pub fn start(client: String, post: Post<Voice>) -> Link {
    let (tx, rx): (Sender<Cmd>, Receiver<Cmd>) = channel();
    let wake = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default();
    let link = Link { tx, wake: wake.0 as isize };
    let wake = wake.0 as isize;
    crate::util::thread("discord", move || unsafe {
        let wake = HANDLE(wake as _);
        let read_event = CreateEventW(None, true, false, None).unwrap_or_default();
        let mut client = client;
        let mut pipe: Option<Pipe> = None;
        let mut v = Voice::default();
        let mut last = Voice { connected: true, ..Default::default() };
        let mut nonce = 0u64;
        let mut asked = false;
        let next = |n: &mut u64| {
            *n += 1;
            *n
        };
        loop {
            // Commands first: they may open the pipe.
            while let Ok(c) = rx.try_recv() {
                match c {
                    Cmd::Connect => {}
                    Cmd::App(id, secret) => {
                        if let Some(s) = secret.filter(|s| !s.is_empty()) {
                            crate::vault::keep(SECRET, "discord", &s);
                        }
                        if id != client {
                            client = id;
                            pipe = None;
                        }
                    }
                    Cmd::SignIn => {
                        v.trouble = None;
                        match &pipe {
                            // Discord has said it is ready: ask now. Otherwise it is asked once it is.
                            Some(p) if v.connected => {
                                p.send(&d::authorize(&client, next(&mut nonce)));
                            }
                            _ => asked = true,
                        }
                    }
                    Cmd::SignOut => {
                        crate::vault::forget(TOKEN);
                        crate::vault::forget(SECRET);
                        pipe = None;
                        v = Voice::default();
                    }
                    Cmd::Mute(on) | Cmd::Deafen(on) if v.signed_in => {
                        if let Some(p) = &pipe {
                            let is_mute = matches!(c, Cmd::Mute(_));
                            p.send(&if is_mute { d::mute(on, next(&mut nonce)) } else { d::deafen(on, next(&mut nonce)) });
                        }
                    }
                    Cmd::Input(ref id) | Cmd::Output(ref id) if v.signed_in => {
                        if let Some(p) = &pipe {
                            let bytes = if matches!(c, Cmd::Input(_)) { d::input(id, next(&mut nonce)) } else { d::output(id, next(&mut nonce)) };
                            p.send(&bytes);
                        }
                    }
                    Cmd::HangUp if v.signed_in => {
                        if let Some(p) = &pipe {
                            p.send(&d::hang_up(next(&mut nonce)));
                        }
                    }
                    _ => {}
                }
                if pipe.is_none() && !client.is_empty() {
                    pipe = Pipe::open(read_event);
                    match &pipe {
                        Some(p) => {
                            p.send(&d::handshake(&client));
                        }
                        None => v = Voice { trouble: v.trouble, ..Default::default() },
                    }
                }
            }
            // What Discord said.
            if let Some(p) = &mut pipe {
                if WaitForSingleObject(p.read.hEvent, 0) == WAIT_OBJECT_0 && p.take().is_none() {
                    pipe = None;
                    v = Voice { trouble: v.trouble, ..Default::default() };
                }
            }
            if let Some(p) = &mut pipe {
                while let Some((op, msg, used)) = d::unframe(&p.buf) {
                    p.buf.drain(..used);
                    match op {
                        d::PING => {
                            p.send(&d::frame(d::PONG, &msg));
                        }
                        d::CLOSE => {
                            v.connected = false;
                            if msg["message"].as_str().is_some_and(|m| m.contains("Client ID")) {
                                v.trouble = Some("Discord does not know this Client ID");
                            }
                        }
                        _ => match d::heard(&msg) {
                            Heard::Ready => {
                                v.connected = true;
                                match token(&client) {
                                    Some(t) => {
                                        p.send(&d::authenticate(&t, next(&mut nonce)));
                                    }
                                    None if asked => {
                                        p.send(&d::authorize(&client, next(&mut nonce)));
                                    }
                                    None => {}
                                }
                            }
                            Heard::Code(code) => {
                                asked = false;
                                match exchange(&client, &code) {
                                    Ok(t) => {
                                        p.send(&d::authenticate(&t, next(&mut nonce)));
                                    }
                                    Err(e) => v.trouble = Some(e),
                                }
                            }
                            Heard::Authenticated => {
                                v.signed_in = true;
                                v.trouble = None;
                                for evt in ["VOICE_SETTINGS_UPDATE", "VOICE_CHANNEL_SELECT"] {
                                    p.send(&d::subscribe(evt, next(&mut nonce)));
                                }
                                p.send(&d::command("GET_VOICE_SETTINGS", serde_json::json!({}), next(&mut nonce)));
                                p.send(&d::command("GET_SELECTED_VOICE_CHANNEL", serde_json::json!({}), next(&mut nonce)));
                            }
                            Heard::Refused(_) => {
                                // A token that is no good any more is forgotten; asking again is up to the user.
                                crate::vault::forget(TOKEN);
                                v.signed_in = false;
                                v.trouble = Some("Discord did not let SleekTB in. Connect again");
                                asked = false;
                            }
                            Heard::Voice { mute, deaf, input, output } => {
                                (v.mute, v.deaf) = (mute, deaf);
                                // An update about one thing may leave the lists out.
                                if !input.all.is_empty() || !input.chosen.is_empty() {
                                    v.input = input;
                                }
                                if !output.all.is_empty() || !output.chosen.is_empty() {
                                    v.output = output;
                                }
                            }
                            Heard::Channel(c) => v.channel = c,
                            Heard::Other => {
                                if msg["evt"].as_str() == Some("VOICE_CHANNEL_SELECT") {
                                    p.send(&d::command("GET_SELECTED_VOICE_CHANNEL", serde_json::json!({}), next(&mut nonce)));
                                }
                            }
                        },
                    }
                }
            }
            if v != last {
                last = v.clone();
                post(v.clone());
            }
            // Sleep until Discord says something or we are asked for something.
            match &pipe {
                Some(p) => {
                    WaitForMultipleObjects(&[p.read.hEvent, wake], false, INFINITE);
                }
                None => {
                    WaitForSingleObject(wake, INFINITE);
                }
            }
        }
    });
    link
}
