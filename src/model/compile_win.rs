//! Config to winws2 configuration lines (section 5). Filled by slice 7.

use super::validate::Issue;
use super::Config;

pub struct OutFile {
    pub name: String,
    pub content: String,
}

pub struct Compiled {
    pub lines: Vec<String>,
    pub files: Vec<OutFile>,
    pub issues: Vec<Issue>,
}

pub struct Paths {
    pub install_dir: String,
}

pub fn compile_windows(_cfg: &Config, _paths: &Paths) -> Compiled {
    Compiled {
        lines: Vec::new(),
        files: Vec::new(),
        issues: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s0a_7_compile_windows_returns_empty_results_until_slice_7() {
        let out = compile_windows(
            &Config::default(),
            &Paths {
                install_dir: "C:\\zapret2".into(),
            },
        );
        assert!(out.lines.is_empty() && out.files.is_empty() && out.issues.is_empty());
    }
}
