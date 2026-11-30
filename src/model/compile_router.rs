//! Config to OpenWrt configuration variables and NFQWS2_OPT (section 5). Filled by slice 15.

use super::compile_win::OutFile;
use super::validate::Issue;
use super::Config;

pub struct RouterOut {
    pub vars: Vec<(String, String)>,
    pub nfqws2_opt: String,
    pub files: Vec<OutFile>,
    pub issues: Vec<Issue>,
}

pub fn compile_router(_cfg: &Config) -> RouterOut {
    RouterOut {
        vars: Vec::new(),
        nfqws2_opt: String::new(),
        files: Vec::new(),
        issues: Vec::new(),
    }
}
