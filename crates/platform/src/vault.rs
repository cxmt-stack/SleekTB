//! Secrets in the credential vault of the user, on this PC only; never in a file of ours.
use windows::core::*;
use windows::Win32::Security::Credentials::*;

/// Keeps `secret` under `name`, which is prefixed with `Smooth/`.
pub fn keep(name: &str, user: &str, secret: &str) -> bool {
    let mut target: Vec<u16> = format!("Smooth/{name}").encode_utf16().chain([0]).collect();
    let mut user: Vec<u16> = user.encode_utf16().chain([0]).collect();
    let mut blob = secret.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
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
pub fn read(name: &str) -> Option<String> {
    unsafe {
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        CredReadW(&HSTRING::from(format!("Smooth/{name}")), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let s = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let out = String::from_utf8(s.to_vec()).ok();
        CredFree(p as _);
        out
    }
}
pub fn forget(name: &str) {
    unsafe {
        let _ = CredDeleteW(&HSTRING::from(format!("Smooth/{name}")), CRED_TYPE_GENERIC, None);
    }
}
