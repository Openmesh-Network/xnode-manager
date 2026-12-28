use std::path::PathBuf;

use crate::common::path::get_scoped_path;

pub fn config_dir() -> PathBuf {
    get_scoped_path(&["host"], &["config"])
}

pub fn result_link() -> PathBuf {
    get_scoped_path(&["host"], &["new-result"])
}
