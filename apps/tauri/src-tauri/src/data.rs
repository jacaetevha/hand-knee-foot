//! Where the data lives: `HKF_DATA_DIR`, or the OS data folder shared with
//! the Dioxus app (spec §2), and `--reset-theme`.

use std::ffi::OsString;

use hkf_core::error::StoreError;
use hkf_core::store::Store;

/// `Some(dir)` (the value of `HKF_DATA_DIR`) opens that folder; `None` the OS data folder.
pub fn open_store(data_dir: Option<OsString>) -> Result<Store, StoreError> {
    match data_dir {
        Some(dir) => Store::open(dir),
        None => Store::open_default(),
    }
}

/// True when `--reset-theme` is among the arguments.
pub fn wants_reset_theme(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == "--reset-theme")
}
