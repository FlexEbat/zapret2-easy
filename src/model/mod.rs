//! Configuration model of section 4.2 and the API of section 5.

pub mod compile_router;
pub mod compile_win;
pub mod describe;
pub mod grammar;
pub mod import;
pub mod presets;
#[cfg(test)]
mod roundtrip;
pub mod storage;
#[cfg(test)]
pub(crate) mod testkit;
pub mod validate;

use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Value {
    Flag(bool),
    Int(i64),
    Text(String),
    List(Vec<String>),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub value: Value,
}

/// One `--lua-desync` instance.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Call {
    pub func: String,
    pub args: Vec<Entry>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Step {
    Payload(Vec<String>),
    OutRange(String),
    InRange(String),
    Desync(Call),
    /// A line inside a profile that the importer did not recognise, kept in place.
    Raw(String),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub skip: bool,
    pub is_template: bool,
    pub imports: Vec<String>,
    pub filters: Vec<Entry>,
    pub steps: Vec<Step>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub globals: Vec<Entry>,
    pub lua_init: Vec<String>,
    pub blobs: Vec<String>,
    pub profiles: Vec<Profile>,
    pub templates: Vec<Profile>,
    pub router: Vec<Entry>,
    pub blockcheck: Vec<Entry>,
    pub unknown: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Windows,
    Router,
}

// The API of section 5, consumed from slice 6 on.
#[allow(unused_imports)]
pub use compile_router::{compile_router, RouterOut};
#[allow(unused_imports)]
pub use compile_win::{compile_windows, Compiled, OutFile, Paths};
#[allow(unused_imports)]
pub use describe::describe;
#[allow(unused_imports)]
pub use import::{import_args, import_conf, Imported};
#[allow(unused_imports)]
pub use presets::{apply_preset, presets, Preset};
#[allow(unused_imports)]
pub use storage::{load, save, LoadError, SaveError};
#[allow(unused_imports)]
pub use validate::{validate, validate_config, ErrorCode, Issue};
