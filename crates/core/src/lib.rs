//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod bubble;
pub mod calc;
pub mod calls;
pub mod codes;
pub mod config;
pub mod cursor;
pub mod date;
pub mod discord;
pub mod downloads;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod mail;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod session;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod tile;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
/// What Windows knows it by: the data folder, the vault, the registry, the sign-in task. It must stay, or
/// everything kept so far would be lost.
pub const APP: &str = "Smooth";
/// The name people see.
pub const NAME: &str = "SleekTB";
/// Who made this edition.
pub const AUTHOR: &str = "Comet";
/// On Discord.
pub const HANDLE: &str = "@cxmt";
/// Where it is published.
pub const HOME_PAGE: &str = "https://github.com/cxmt-stack/smooth-plus";
