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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_compile_router_returns_empty_results_until_slice_15() {
        let out = compile_router(&Config::default());
        assert!(
            out.vars.is_empty()
                && out.nfqws2_opt.is_empty()
                && out.files.is_empty()
                && out.issues.is_empty()
        );
    }
}
