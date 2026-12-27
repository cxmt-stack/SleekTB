//! The menu of the desktop, in Smooth's own glass: Windows is asked for the entries it would show there
//! (for the background, or for the icon under the pointer), and carries out the one that is chosen.
//!
//! A low-level mouse hook notices a right click on the desktop and keeps it from Explorer. It only looks at
//! which window is under the pointer, so it always returns in time.
use crate::Post;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// One line of the menu: what it says, the number Windows knows it by, whether it can be chosen,
/// and how deep it lies (1 for an entry of a submenu). An empty label is a separator.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    pub id: u32,
    pub enabled: bool,
    pub depth: u8,
}

/// The menu at that point of the desktop, in physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub entries: Vec<Entry>,
    pub x: i32,
    pub y: i32,
}

pub enum Cmd {
    Open(i32, i32),
    Invoke(u32),
    Close,
}

/// Whether the hook takes right clicks on the desktop.
pub static ON: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static DOWN: AtomicBool = AtomicBool::new(false);

fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
/// The icons of the desktop, or the empty space among them.
fn desktop_at(x: i32, y: i32) -> bool {
    unsafe {
        let h = WindowFromPoint(POINT { x, y });
        if h.is_invalid() || class(h) != "SysListView32" {
            return false;
        }
        let Ok(view) = GetParent(h) else { return false };
        let Ok(top) = GetParent(view) else { return false };
        class(view) == "SHELLDLL_DefView" && matches!(class(top).as_str(), "Progman" | "WorkerW")
    }
}

/// Listens for right clicks on the desktop; `to` receives where they were.
pub fn hook(to: Sender<Cmd>) {
    static TO: std::sync::Mutex<Option<Sender<Cmd>>> = std::sync::Mutex::new(None);
    *TO.lock().unwrap() = Some(to);
    unsafe extern "system" fn proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code >= 0 && ON.load(Relaxed) {
            let m = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
            // What another program made up is left alone.
            let injected = m.flags & LLMHF_INJECTED != 0;
            match w.0 as u32 {
                WM_RBUTTONDOWN if !injected && desktop_at(m.pt.x, m.pt.y) => {
                    DOWN.store(true, Relaxed);
                    return LRESULT(1);
                }
                WM_RBUTTONUP if DOWN.swap(false, Relaxed) => {
                    if let Some(t) = TO.lock().ok().and_then(|t| t.clone()) {
                        let _ = t.send(Cmd::Open(m.pt.x, m.pt.y));
                    }
                    return LRESULT(1);
                }
                _ => {}
            }
        }
        unsafe { CallNextHookEx(None, code, w, l) }
    }
    crate::util::thread("mouse", move || unsafe {
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(proc), None, 0);
        HOOK_THREAD.store(GetCurrentThreadId(), Relaxed);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
        HOOK_THREAD.store(0, Relaxed);
    });
}
pub fn unhook() {
    let t = HOOK_THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// The name of the desktop icon under the point, if there is one there.
fn icon_at(ui: &IUIAutomation, x: i32, y: i32) -> Option<String> {
    unsafe {
        let e = ui.ElementFromPoint(POINT { x, y }).ok()?;
        (e.CurrentControlType().ok()? == UIA_ListItemControlTypeId).then(|| e.CurrentName().ok().map(|n| n.to_string()))?
    }
}

fn strip(s: &str) -> String {
    let s = s.split('\t').next().unwrap_or("");
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '&' {
            if it.peek() == Some(&'&') {
                out.push('&');
                it.next();
            }
            continue;
        }
        out.push(c);
    }
    out.trim().to_string()
}

fn read(menu: HMENU, cm: &IContextMenu, depth: u8, out: &mut Vec<Entry>) {
    unsafe {
        let n = GetMenuItemCount(Some(menu));
        let cm2: Option<IContextMenu2> = cm.cast().ok();
        for i in 0..n.max(0) as u32 {
            let mut buf = [0u16; 256];
            let mut info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STRING | MIIM_ID | MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU,
                dwTypeData: PWSTR(buf.as_mut_ptr()),
                cch: buf.len() as u32,
                ..Default::default()
            };
            if GetMenuItemInfoW(menu, i, true, &mut info).is_err() {
                continue;
            }
            if info.fType.contains(MFT_SEPARATOR) {
                if out.last().is_some_and(|e| !e.label.is_empty()) {
                    out.push(Entry { label: String::new(), id: 0, enabled: false, depth });
                }
                continue;
            }
            let label = strip(&String::from_utf16_lossy(&buf[..info.cch as usize]));
            if label.is_empty() {
                // Drawn by its owner, with no words of its own.
                continue;
            }
            let enabled = !info.fState.contains(MFS_DISABLED) && !info.fState.contains(MFS_GRAYED);
            if !info.hSubMenu.is_invalid() && depth == 0 {
                // Submenus fill themselves when they are about to be shown.
                if let Some(c) = &cm2 {
                    let _ = c.HandleMenuMsg(WM_INITMENUPOPUP, WPARAM(info.hSubMenu.0 as usize), LPARAM(i as isize));
                }
                out.push(Entry { label, id: 0, enabled: false, depth });
                read(info.hSubMenu, cm, 1, out);
                continue;
            }
            out.push(Entry { label, id: info.wID, enabled, depth });
        }
        while out.last().is_some_and(|e| e.label.is_empty()) {
            out.pop();
        }
    }
}

fn menu_for(name: Option<&str>) -> Result<(IContextMenu, HMENU)> {
    unsafe {
        let desk = SHGetDesktopFolder()?;
        let cm: IContextMenu = match name {
            None => desk.CreateViewObject(GetShellWindow())?,
            Some(name) => {
                let mut list: Option<IEnumIDList> = None;
                let _ = desk.EnumObjects(GetShellWindow(), (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0) as u32, &mut list);
                let list = list.ok_or(Error::empty())?;
                let mut found = None;
                loop {
                    let mut one = [std::ptr::null_mut::<ITEMIDLIST>()];
                    let mut got = 0;
                    if list.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                        break;
                    }
                    let mut s = Default::default();
                    if desk.GetDisplayNameOf(one[0], SHGDN_NORMAL, &mut s).is_ok() {
                        let mut text = PWSTR::null();
                        if StrRetToStrW(&mut s, Some(one[0]), &mut text).is_ok() {
                            let t = text.to_string().unwrap_or_default();
                            CoTaskMemFree(Some(text.0 as _));
                            if t == name {
                                found = Some(one[0]);
                                break;
                            }
                        }
                    }
                    CoTaskMemFree(Some(one[0] as _));
                }
                let pidl = found.ok_or(Error::empty())?;
                let r: Result<IContextMenu> = desk.GetUIObjectOf(GetShellWindow(), &[pidl as *const ITEMIDLIST], None);
                CoTaskMemFree(Some(pidl as _));
                r?
            }
        };
        let m = CreatePopupMenu()?;
        cm.QueryContextMenu(m, 0, 1, 0x7FFF, CMF_NORMAL | CMF_CANRENAME).ok()?;
        Ok((cm, m))
    }
}

/// The thread that owns the menu while it is shown, because its entries only mean something to it.
pub fn start(post: Post<Option<Shown>>) -> Sender<Cmd> {
    let (tx, rx): (Sender<Cmd>, Receiver<Cmd>) = channel();
    hook(tx.clone());
    crate::util::thread("shell-menu", move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let ui: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
        let mut open: Option<(IContextMenu, HMENU, i32, i32)> = None;
        for cmd in rx {
            match cmd {
                Cmd::Open(x, y) => {
                    if let Some((_, m, ..)) = open.take() {
                        let _ = DestroyMenu(m);
                    }
                    let name = ui.as_ref().and_then(|u| icon_at(u, x, y));
                    match menu_for(name.as_deref()) {
                        Ok((cm, m)) => {
                            let mut entries = vec![];
                            read(m, &cm, 0, &mut entries);
                            open = Some((cm, m, x, y));
                            post(Some(Shown { entries, x, y }));
                        }
                        Err(_) => post(None),
                    }
                }
                Cmd::Invoke(id) => {
                    if let Some((cm, m, x, y)) = open.take() {
                        let info = CMINVOKECOMMANDINFOEX {
                            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                            // Unicode, a point to invoke at, and allowed to finish later.
                            fMask: 0x0000_4000 | CMIC_MASK_PTINVOKE | 0x0010_0000,
                            hwnd: GetShellWindow(),
                            lpVerb: PCSTR((id - 1) as usize as *const u8),
                            lpVerbW: PCWSTR((id - 1) as usize as *const u16),
                            nShow: SW_SHOWNORMAL.0,
                            ptInvoke: POINT { x, y },
                            ..Default::default()
                        };
                        let _ = cm.InvokeCommand(&info as *const _ as *const CMINVOKECOMMANDINFO);
                        let _ = DestroyMenu(m);
                    }
                }
                Cmd::Close => {
                    if let Some((_, m, ..)) = open.take() {
                        let _ = DestroyMenu(m);
                    }
                }
            }
        }
    });
    tx
}

/// What the menu would hold, without showing or doing anything: for `probe`.
pub fn entries(name: Option<&str>) -> Vec<Entry> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut out = vec![];
        if let Ok((cm, m)) = menu_for(name) {
            read(m, &cm, 0, &mut out);
            let _ = DestroyMenu(m);
        }
        out
    }
}
