//! Email: reading the inbox over IMAP with TLS, through the sockets Windows has, and keeping the app
//! password in the Windows credential vault, never in a file of ours.
use smooth_core::mail::{self, Mail};
use windows::core::*;
use windows::Networking::HostName;
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};
use windows::Win32::Security::Credentials::*;

fn target(address: &str) -> HSTRING {
    HSTRING::from(format!("Smooth/mail/{}", address.to_lowercase()))
}

/// Keeps the password for this address in the vault of the user, on this PC only.
pub fn keep(address: &str, password: &str) -> bool {
    let mut name: Vec<u16> = format!("Smooth/mail/{}", address.to_lowercase()).encode_utf16().chain([0]).collect();
    let mut user: Vec<u16> = address.encode_utf16().chain([0]).collect();
    let mut blob = password.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    let ok = unsafe { CredWriteW(&c, 0).is_ok() };
    blob.fill(0);
    ok
}
fn password(address: &str) -> Option<String> {
    unsafe {
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        CredReadW(&target(address), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let s = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let out = String::from_utf8(s.to_vec()).ok();
        CredFree(p as _);
        out
    }
}
pub fn forget(address: &str) {
    unsafe {
        let _ = CredDeleteW(&target(address), CRED_TYPE_GENERIC, None);
    }
}

struct Imap {
    _socket: StreamSocket,
    r: DataReader,
    w: DataWriter,
    buf: Vec<u8>,
    n: u32,
    hello: String,
}
impl Imap {
    fn open(host: &str) -> Result<Imap> {
        let socket = StreamSocket::new()?;
        socket.ConnectWithProtectionLevelAsync(&HostName::CreateHostName(&HSTRING::from(host))?, h!("993"), SocketProtectionLevel::Tls12)?.join()?;
        let r = DataReader::CreateDataReader(&socket.InputStream()?)?;
        r.SetInputStreamOptions(InputStreamOptions::Partial)?;
        let w = DataWriter::CreateDataWriter(&socket.OutputStream()?)?;
        let mut me = Imap { _socket: socket, r, w, buf: vec![], n: 0, hello: String::new() };
        me.hello = me.line()?;
        Ok(me)
    }
    /// One line of the answer, without its end.
    fn line(&mut self) -> Result<String> {
        loop {
            if let Some(i) = self.buf.windows(2).position(|w| w == b"\r\n") {
                let l = String::from_utf8_lossy(&self.buf[..i]).into_owned();
                self.buf.drain(..i + 2);
                return Ok(l);
            }
            if self.buf.len() > 4 << 20 {
                return Err(Error::empty());
            }
            let n = self.r.LoadAsync(16 * 1024)?.join()?;
            if n == 0 {
                return Err(Error::empty());
            }
            let mut b = vec![0u8; n as usize];
            self.r.ReadBytes(&mut b)?;
            self.buf.extend(b);
        }
    }
    /// Sends a command and returns what came back, the last line being the tagged answer.
    fn ask(&mut self, cmd: &str) -> Result<(Vec<String>, String)> {
        self.n += 1;
        let tag = format!("a{}", self.n);
        self.w.WriteString(&HSTRING::from(format!("{tag} {cmd}\r\n")))?;
        self.w.StoreAsync()?.join()?;
        let mut lines = vec![];
        loop {
            let l = self.line()?;
            if let Some(rest) = l.strip_prefix(&format!("{tag} ")) {
                return Ok((lines, rest.to_string()));
            }
            lines.push(l);
        }
    }
}

/// What the inbox has that was not read yet, newest first, at most `most`, or why it could not be read.
pub fn unread(address: &str, most: usize) -> std::result::Result<Vec<Mail>, &'static str> {
    let pass = password(address).ok_or("No password is kept for this address")?;
    let (host, _) = mail::server(address);
    let mut c = Imap::open(&host).map_err(|_| "The mail server could not be reached")?;
    let fail = |_| "The connection to the mail server broke";
    let (_, ok) = c.ask(&format!("LOGIN {} {}", mail::quote(address), mail::quote(&pass))).map_err(fail)?;
    if !ok.starts_with("OK") {
        return Err(mail::refusal(&ok));
    }
    // EXAMINE opens it read-only, so nothing changes to read.
    let (_, ok) = c.ask("EXAMINE INBOX").map_err(fail)?;
    if !ok.starts_with("OK") {
        return Err("The inbox could not be opened");
    }
    let (lines, _) = c.ask("SEARCH UNSEEN").map_err(fail)?;
    let mut ids = mail::found(&lines);
    ids.sort_unstable();
    let ids: Vec<String> = ids.iter().rev().take(most).map(u32::to_string).collect();
    let mut out = vec![];
    if !ids.is_empty() {
        let (lines, _) = c.ask(&format!("FETCH {} (UID BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)])", ids.join(","))).map_err(fail)?;
        out = mail::fetched(&lines);
        out.sort_by_key(|m| std::cmp::Reverse(m.uid));
    }
    let _ = c.ask("LOGOUT");
    Ok(out)
}

/// What the server of this address says first, without signing in: whether it can be reached at all.
pub fn greeting(address: &str) -> Option<String> {
    let (host, _) = mail::server(address);
    Imap::open(&host).ok().map(|c| c.hello)
}
