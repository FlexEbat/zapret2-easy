# tech.md: zapret2-easy specification

**Version: v1** (2026-11-23)

**Based on template: t1**

**Localization: deferred**

Changelog:

- v1: first specification of zapret2-easy. Frozen in slice 0A: the settings catalog types (section 4), the configuration model and its compiler API (section 5), the UI primitive set (section 6), the validation codes (section 8). Appendix B holds the full catalog of settings taken from the zapret2 manual (`docs/manual.md`), each one with a plain-language explanation. Localization of this file and of the documents is deferred to slice L. The product itself already ships Russian and English.

---

## 0. How to read this file

This is the source of truth of the project. Read it before every task and follow it as written.

- Names of entities, fields, types, functions, settings and tasks come from here. Do not invent your own.
- If a contract is missing here: STOP and output a `CONTRACT GAP` block (section 13). Do not write code with an invented type.
- Only the project owner edits this file. Every contract change raises the version at the top. While `Localization: deferred`, there are no translations of `tech.md`; after slice L the owner updates them too (section 17).
- Work on one slice per session. Stages and slices are in section 15, go through them top to bottom.
- Read only `tech.md`. Translations are mirrors for people. If they differ, `tech.md` wins.
- Appendix B (the settings catalog) is part of the contract. A setting that is not in Appendix B does not exist in the product. A setting that is in Appendix B and is not implemented means the product is not finished.

Project parameters:

| parameter                          | value in this project                                              |
| ---------------------------------- | ------------------------------------------------------------------ |
| project name                       | zapret2-easy                                                       |
| language of the `tech.md` source   | en                                                                 |
| product and document languages     | ru, en                                                             |
| default product language           | ru                                                                 |
| stack profile                      | A.3 (Rust)                                                         |
| compiler version                   | Rust 1.75 minimum (`rust-version`), CI uses the stable toolchain   |
| task runner                        | `just`                                                             |
| CI platform                        | GitHub Actions                                                     |
| delivery                           | one Windows x64 `.exe`; generated command lines for OpenWrt routers |
| has a user interface               | yes (native desktop, egui)                                         |
| has users and authentication       | no                                                                 |
| localization                       | deferred to slice L for documents; the product UI already has ru and en |
| license                            | MIT                                                                |

The upstream project is [bol-van/zapret2](https://github.com/bol-van/zapret2). Its manual (`docs/manual.md`) is the reference for every setting. When this file and the manual disagree about what a zapret2 option does, the manual of the pinned zapret2 version wins and the owner must be asked through `CONTRACT GAP`. The pinned version is recorded in `ZAPRET2_PINNED` in section 2.

---

## 1. Project

zapret2-easy is a desktop program for Windows 10 and 11 (64-bit) that installs the official zapret2 release, finds working settings for the user's internet provider, and lets a non-expert change every setting of zapret2 without reading its manual. It also generates ready commands and configuration for routers running OpenWrt. Every option in the zapret2 manual is available in the program, each one with a plain-language name, a one-sentence explanation, a safe default and a warning where it can hurt.

Goal: a finished product, not an MVP. It covers the whole function list below, survives updates and failures, has documentation, translations and a release pipeline. Non-goals: a VPN or proxy client, a tunnel or any traffic encryption; a replacement for the zapret2 engine (the program only configures and runs `winws2.exe`); local mode for Linux and BSD desktops; Windows on ARM64; editing or writing Lua scripts; downloading third-party blocklists on its own (the user may import a list from a file or an address they give); telemetry of any kind.

Function list (each becomes a slice or a part of a slice in section 15):

1. Install, verify and update the official zapret2 release (only the repository `bol-van/zapret2`).
2. Strategy sweep over a broad set of sites and a coverage plan (one main strategy for all traffic plus extra strategies for single domains).
3. Windows service `winws2`: install, start, stop, autostart, tray control.
4. Site check, diagnostics report.
5. Application settings: language, theme, tray, export and import, self-update.
6. Settings catalog: every zapret2 option as a typed, validated, explained setting (Appendix B).
7. Settings screens with three levels (Basic, Advanced, Expert), search, plain-language help, live preview of the generated command line.
8. Traffic selection: profiles, templates, protocol and port filters, payload and counter ranges.
9. Windows capture settings (WinDivert filters, network filters).
10. Domain and IP lists, exclusions, automatic lists, IP cache, server mode.
11. Methods: every desync function of zapret2 with its arguments, including the standard argument sets.
12. Automation: failure detection, strategy rotation, repetition and conditions.
13. OpenWrt: the router `config` file variables, the generated `NFQWS2_OPT`, blockcheck2 variables.
14. Presets, import of an existing `winws2` configuration file, and a "what does my configuration do" explanation.

Environment and trust: the program runs on the user's own computer with administrator rights, because installing a driver-based service needs them. It stores only its own settings file and the generated zapret2 configuration. It never stores passwords, SSH keys or tokens. The threats are a tampered download, a malicious configuration file or list imported by the user, command injection through a setting value, and a configuration that cuts the user's internet access.

Non-functional requirements. Each has a number or a checkable condition, otherwise slice E has nothing to verify.

| requirement           | value                                                                                         |
| --------------------- | --------------------------------------------------------------------------------------------- |
| catalog completeness  | 100% of the options in the pinned manual are in Appendix B or in the exclusion list (Appendix C), checked by a test |
| data volume           | a configuration with 20 profiles, 200 steps and 5000 domains compiles in under 100 ms         |
| response time         | the settings screen redraws a frame in under 16 ms with the full catalog loaded, search results in under 50 ms |
| memory                | under 200 MB resident with the largest configuration above                                   |
| platforms             | Windows 10 and 11 x64 for the program; OpenWrt 22.03 and newer for generated router output   |
| failure behaviour     | a failed save keeps the previous settings file; a crash never leaves a half-written file     |
| upgrade               | settings files written by v0.2.0 and v0.3.0 open and migrate without loss                    |
| trial period          | 7 days of a release candidate on a real machine and a real router before the release                |
| backup                | the settings file and the generated configuration are copied before every migration and before every overwrite by "Save" |
| observability         | a structured log file, a diagnostics report, program and schema versions shown in the UI and `--version` |

> Why the non-goals matter: every "do not" item in a slice follows from here or from the slice limits.

---

## 2. Stack

- Runtime: Rust, minimum 1.75, recorded in `rust-toolchain.toml` and in `rust-version` of `Cargo.toml`.
- Language and framework: Rust 2021, `eframe` and `egui` 0.27 (glow backend).
- Storage: one JSON file `settings.json` in the directory named by the environment variable `ZAPRET2_EASY_HOME`. If the variable is not set: `%APPDATA%\zapret2-easy` on Windows, `$XDG_CONFIG_HOME/zapret2-easy` or `~/.config/zapret2-easy` elsewhere.
- Pinned upstream: `ZAPRET2_PINNED` is the zapret2 version the catalog was written against, currently `v1.0.7`. The program installs the latest release at run time. A newer release may add options the catalog does not know; import keeps them as raw lines (section 4) and the diagnostics report names the version.
- Dependencies: `eframe` (window and UI), `serde` and `serde_json` (settings file), `tray-icon` (Windows only, optional feature `tray`). Dev dependencies: `proptest`. New dependencies appear only through `CONTRACT GAP`. Forbidden: async runtimes, web frameworks, ORMs, regular-expression crates (every grammar in section 8 is hand-written and tested), crates that spawn a shell.

Check commands. Task names are the same in every stack. They run through `just`.

| task        | what it does                                                         | command                                                                     |
| ----------- | -------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `fmt`       | formatting check without changes                                     | `cargo fmt --all --check`                                                   |
| `fmt-write` | formatting with changes                                              | `cargo fmt --all`                                                           |
| `lint`      | static analysis including the security rules of section 18           | `cargo clippy --all-targets --all-features -- -D warnings`                  |
| `types`     | compile without running, warnings are errors                         | `cargo check --all-targets --all-features`                                  |
| `test`      | unit, integration and property tests                                 | `cargo test --all-features`                                                 |
| `cov`       | the same tests with coverage and the thresholds of section 9         | `cargo llvm-cov --all-features --fail-under-lines 90`                       |
| `docs`      | `check-docs` (section 17)                                            | `cargo run --bin check-docs`                                                |
| `criteria`  | `check-criteria` (section 9)                                         | `cargo run --bin check-criteria`                                            |
| `commit`    | `check-commit-msg` (section 11)                                      | `cargo run --bin check-commit-msg`                                          |
| `build`     | release build of the program                                         | `cargo build --release --locked`                                            |
| `e2e`       | integration tests of the built binary in `tests/e2e`                 | `cargo test --test e2e --release`                                           |
| `mut`       | mutation testing of the pure modules                                 | `cargo mutants`                                                             |
| `audit`     | dependency vulnerabilities                                           | `cargo audit` and `cargo deny check`                                        |
| `secrets`   | secrets in the repository and its history                            | `gitleaks detect`                                                           |
| `hooks`     | install git hooks                                                    | `lefthook install`                                                          |
| `gate`      | composite: `fmt`, `lint`, `types`, `docs`, `criteria`, `cov`         | composite                                                                   |
| `gate-full` | composite: `gate`, `build`, `e2e`                                    | composite                                                                   |

The scripts `check-docs`, `check-criteria`, `check-commit-msg` are Rust binaries in `src/bin/`. Their behaviour is described in sections 9, 11 and 17. Each has its own tests (slice 0B).

---

## 3. Folder structure

```
.github/workflows/ci.yml, release.yml    CI, release
.github/dependabot.yml                   dependency updates
rust-toolchain.toml, Cargo.toml, Cargo.lock, deny.toml, justfile
lefthook.yml                             pre-commit, commit-msg, pre-push
assets/app.manifest, assets/icon.ico     administrator manifest, icon
LICENSE
tech.md  + translations                  section 17, created by slice L
README, CONTRIBUTING, SECURITY, CHANGELOG  + translations
src/
  main.rs                                window start, version flag
  i18n.rs                                tr(), t! macro, script phrase table, Lang
  icon.rs                                program icon drawn in code
  theme.rs                               palettes (dark, light), egui style
  settings.rs                            application settings file (language, theme, paths), migration
  runner.rs                              background processes, task list, stop flag
  parse.rs                               ANSI cleanup, check-line parser
  domains.rs                             domain normalising, cleaning, sampling, broad default set
  explain.rs                             plain-language description of a strategy string
  sweep.rs                               candidate strategies, parallel site tests, coverage plan
  cmds.rs                                PowerShell scripts: install, update, service, diagnostics, self-update
  tray.rs                                tray icon (Windows)
  catalog/
    mod.rs                               Def, Kind, Level, Risk, Where, Text, all(), get(), by_flag(), search()
    global.rs                            rows of Appendix B.1
    profile.rs                           rows of B.2 and B.3
    capture.rs                           rows of B.4 and B.5
    lists.rs                             rows of B.6
    methods.rs                           rows of B.7 to B.9
    automation.rs                        rows of B.10 and B.11
    router.rs                            rows of B.12 and B.13
    texts.rs                             shared plain-language phrases
  model/
    mod.rs                               Config, Profile, Step, Entry, Value, Target
    validate.rs                          validate(), validate_config(), error codes
    grammar.rs                           ports, counters, markers, hex, identifiers, domains, addresses
    compile_win.rs                       Config -> winws2 configuration lines and files
    compile_router.rs                    Config -> OpenWrt config variables and NFQWS2_OPT
    import.rs                            winws2 configuration text -> Config
    presets.rs                           named presets
    describe.rs                          Config -> plain-language sentences
    storage.rs                           load, save, atomic write, migration
  ui/
    mod.rs                               page enum, routing, log panel, side navigation
    widgets.rs                           primitives of section 6
    page_overview.rs, page_download.rs, page_sweep.rs, page_check.rs,
    page_service.rs, page_update.rs, page_remove.rs, page_router.rs, page_app.rs
    page_settings.rs                     catalog screens: levels, groups, search
    page_preview.rs                      generated command line, validate, import
  bin/
    check-docs.rs, check-criteria.rs, check-commit-msg.rs
tests/
  helpers/                               config builders, golden-file loader
  fixtures/
    manual-options.txt                   every option name of the pinned manual, one per line
    old-settings/                        settings files of v0.2.0 and v0.3.0
    golden/                              expected compiler output per scenario
  e2e/                                   binary-level scenarios
```

> Hint: the tree goes down to files. The rule "no files beyond the tree" works only on a full tree.

Placement rules:

- Layers do not skip: `ui` calls `model` and `catalog`; `model` never imports `ui`; `catalog` is data only and imports nothing else of the project. Nothing outside `runner.rs`, `sweep.rs`, `cmds.rs` and `tray.rs` starts a process.
- Pure logic (validation, grammar, compile, import, describe, domain cleaning, plan building) lives in files that do no input or output and are tested without the file system.
- Everything the user can read is a `Text { ru, en }` pair that lives in `catalog/` (setting titles and explanations) or is passed through `t!` in `ui/` (screen text). There is no third place.
- Files beyond this tree are not created. A new file needs a `CONTRACT GAP`.

---

## 4. Data contract (frozen after slice 0A)

### 4.1 The catalog entry

Every setting of Appendix B is one `Def` in `src/catalog/`. `Def` lives in `src/catalog/mod.rs`:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Text { pub ru: &'static str, pub en: &'static str }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level { Basic, Advanced, Expert }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Risk { Safe, Careful, Dangerous }

/// Where the setting exists. A setting can exist in both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Where { pub windows: bool, pub router: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope { Global, Profile, InProfile, Function, Router, Blockcheck }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Process, Logging, Engine, Profiles, Filters, Ranges, Capture, Network,
    Lists, AutoList, Cache, Server, Methods, Fooling, Packet, Fragmentation,
    Automation, Router, RouterLists, RouterFirewall, Blockcheck,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Flag,                                   // present or absent: --daemon
    Bool01,                                 // =0 or =1
    Int { min: i64, max: i64 },
    Text { max: usize },
    Path { must_exist: bool },              // file or directory on this computer
    Choice(&'static [&'static str]),        // exactly one of
    ChoiceList(&'static [&'static str]),    // comma-separated subset
    PortList,                               // 80,443,500-1000 with optional ~ and *
    IcmpList,                               // type[:code] list or *
    IpProtoList,                            // raw IP protocol numbers or *
    Counter,                                // conntrack range: -d10, s1<d3, a, x
    Markers,                                // list of position markers
    Marker,                                 // one position marker
    Hex,                                    // 0x followed by hex digits
    Ident,                                  // Lua variable name
    DomainList,
    IpList,                                 // addresses and subnets, IPv4 and IPv6
    BlobSpec,                               // name:[+ofs]@file or name:0xHEX
    Timeouts,                               // S:E:F[:U]
    AutoTtl,                                // delta,min-max
    IfIndex,                                // network adapter number: N or N.M
    Action,                                 // runs something once, never written to a configuration
    Raw,                                    // expert free text, still checked for control characters
}

pub struct Def {
    pub id: &'static str,                   // "g.debug", "p.filter_tcp", "f.fake.blob", "o.mode_filter"
    pub flag: Option<&'static str>,         // "--debug", or None for router variables
    pub var: Option<&'static str>,          // router config variable, e.g. "MODE_FILTER"
    pub scope: Scope,
    pub group: Group,
    pub kind: Kind,
    pub default: Option<&'static str>,      // value the program uses when the setting is unset
    pub level: Level,
    pub risk: Risk,
    pub on: Where,
    pub title: Text,                        // up to 40 characters, no flag names
    pub plain: Text,                        // one sentence, section 6 style rules
    pub synonyms: &'static [&'static str], // extra search words, lowercase English
    pub requires: &'static [&'static str], // ids that must be set for this one to make sense
    pub conflicts: &'static [&'static str],
    pub manual: &'static str,               // heading of the manual section
}
```

Identifier scheme. An id is `<namespace>.<name>`. The name is the flag without the leading `--`, with `-` replaced by `_`. Router variables use the variable name in lowercase. Namespaces:

| namespace | meaning                                                           | Appendix B part |
| --------- | ----------------------------------------------------------------- | --------------- |
| `g`       | global option of the process (not part of any profile)            | B.1             |
| `p`       | profile option: name, template, import, filters                   | B.2, B.3        |
| `r`       | in-profile filter: payload and counter ranges                     | B.3             |
| `w`       | Windows only: capture constructor and logical network filters     | B.4, B.5        |
| `l`       | list and automatic-list options of a profile                      | B.6             |
| `a`       | automation details: failure detection and host memory of `circular` | B.11          |
| `f`       | desync function and its own arguments: `f.<function>.<argument>`  | B.8 to B.11     |
| `s`       | standard argument set shared by many functions: `s.<set>.<argument>` | B.7          |
| `o`       | router `config` file variable                                     | B.12            |
| `b`       | blockcheck2 shell variable                                        | B.13            |

Ids are never renamed. A removed upstream option keeps its id and gets `deprecated` in the manual column of its row only through `CONTRACT GAP`.

### 4.2 The configuration

`src/model/mod.rs`:

```rust
#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Flag(bool),
    Int(i64),
    Text(String),
    List(Vec<String>),      // already split and trimmed
}

#[derive(Clone, PartialEq, Debug)]
pub struct Entry { pub id: String, pub value: Value }

#[derive(Clone, PartialEq, Debug)]
pub struct Call {                         // one --lua-desync instance
    pub func: String,                     // "fake", "multisplit", ... a function of Appendix B.8 to B.11
    pub args: Vec<Entry>,                 // ids "f.<func>.<arg>" and "s.<set>.<arg>"
}

#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    Payload(Vec<String>),                 // --payload
    OutRange(String),                     // --out-range
    InRange(String),                      // --in-range
    Desync(Call),
    Raw(String),                          // a line inside a profile that the importer did not recognise, kept in place
}

#[derive(Clone, PartialEq, Debug)]
pub struct Profile {
    pub name: String,                     // unique inside the configuration
    pub skip: bool,
    pub is_template: bool,
    pub imports: Vec<String>,             // names of templates, applied in order
    pub filters: Vec<Entry>,              // ids "p.*" and "l.*"
    pub steps: Vec<Step>,                 // order is meaningful
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub globals: Vec<Entry>,              // ids "g.*", "w.*"
    pub lua_init: Vec<String>,            // --lua-init values, order is meaningful
    pub blobs: Vec<String>,               // --blob values
    pub profiles: Vec<Profile>,           // order is meaningful: the first match wins
    pub templates: Vec<Profile>,
    pub router: Vec<Entry>,               // ids "o.*"
    pub blockcheck: Vec<Entry>,           // ids "b.*"
    pub unknown: Vec<String>,             // unrecognised lines before the first profile, written back unchanged
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target { Windows, Router }
```

Rules for the model:

- An unset setting is absent from its `Vec<Entry>`. The compiler writes only set settings, never defaults. The default shown in the UI is the catalog default.
- A `Flag` entry is present with `Flag(true)` or absent. `Flag(false)` is never stored.
- Within one profile, the order of `Step` is the order of the generated command line. Moving steps changes behaviour, so the UI offers move up and move down.
- `Profile::name` is limited to 40 characters, characters `A-Z a-z 0-9 _ -`, unique across profiles and templates.

### 4.3 The settings file

`settings.json`, `schema` 2 (files without `schema`, written by v0.2.0 and v0.3.0, are schema 1):

```json
{
  "schema": 2,
  "app": { "...": "AppSettings, see below" },
  "config": { "...": "Config, serialised with serde, field names as in 4.2" }
}
```

`AppSettings` (`src/settings.rs`), names exact:

| field          | type    | meaning                                                         |
| -------------- | ------- | --------------------------------------------------------------- |
| `en`           | bool    | interface language is English (false means Russian)             |
| `light`        | bool    | light theme                                                     |
| `tray`         | bool    | minimise to the tray on close                                   |
| `install_dir`  | string  | where the zapret2 release is installed, default `C:\zapret2`    |
| `domains`      | string  | sweep domain list, one per line, default the broad set          |
| `scan_level`   | int 0-3 | sweep depth: very quick, quick, standard, full                  |
| `test_http3`   | bool    | also test QUIC during the sweep                                 |
| `ipv6`         | bool    | add IPv6 counterparts of TTL parameters                         |
| `list_src`     | string  | last domain-list source (path or address)                       |
| `cfg_path`     | string  | last export or import path                                      |
| `remove_windivert`, `remove_files` | bool | uninstall checkboxes                              |
| `ow_host`, `ow_port`, `ow_version`, `ow_lan` | string | router connection fields                 |
| `level`        | `basic` or `advanced` or `expert` | settings screen level, default `basic`         |
| `show_flags`   | bool    | show the raw option names next to each setting, default false   |
| `legacy`       | `Option<Legacy>` | the schema 1 strategy fields (`tls_strategy`, `quic_strategy`, `tls_extra`, `hosts`, `use_hostlist`) kept unchanged until slice 7 converts them, then `None` |

Migration from schema 1 to 2 (one function in `storage.rs`). Slice 0A moves the old strategy fields into `legacy` and loses nothing; slice 7 runs the conversion below, because it needs `import_args`:

- `tls_strategy` becomes the last TCP profile named `main`, with filters `p.filter_tcp=443` and `p.filter_l7=tls`, steps `OutRange("-d10")` then the parsed strategy by `import.rs`.
- Each `tls_extra` entry becomes a TCP profile named `extra-N`, placed before `main`, with filter `l.hostlist` pointing at the file `guide-hosts-extraN.txt`.
- `quic_strategy` becomes a UDP profile named `quic` after `main`, filters `p.filter_udp=443` and `p.filter_l7=quic`.
- `hosts` with `use_hostlist=true` becomes filter `l.hostlist` on `main` and `quic`.
- The old `tls_strategy`, `quic_strategy`, `tls_extra`, `hosts`, `use_hostlist` fields are dropped after the copy of the old file is written (section 1, backup row).

General rules:

- Names are the same in storage and in code: `snake_case`. The names in the tables above are exact, variants are not invented.
- Times in the diagnostics report and log are UTC, ISO 8601 with `Z`.
- The schema version is a number in the file. A schema change is a new migration through `CONTRACT GAP`; an existing migration is never edited. Files of earlier versions open without loss. A file newer than the program is not opened: the error names the version and the program continues with defaults without overwriting it.
- Fields and entities that are not here are added only through `CONTRACT GAP`.

---

## 5. Data access API (frozen after slice 0A)

The `catalog` module exports only this:

```rust
pub fn all() -> &'static [Def];
pub fn get(id: &str) -> Option<&'static Def>;
pub fn by_flag(flag: &str) -> Option<&'static Def>;                 // "--filter-tcp" -> its Def
pub fn by_var(var: &str) -> Option<&'static Def>;                   // "MODE_FILTER" -> its Def
pub fn search(query: &str, lang: Lang, max: Level) -> Vec<&'static Def>;
pub fn glossary(term: &str) -> Option<Text>;
```

The `model` module exports only this:

```rust
pub struct Issue { pub id: String, pub profile: Option<String>, pub code: ErrorCode, pub detail: String }

pub fn validate(def: &Def, raw: &str) -> Result<Value, ErrorCode>;
pub fn validate_config(cfg: &Config, target: Target) -> Vec<Issue>;

pub struct OutFile { pub name: String, pub content: String }          // list files next to the configuration
pub struct Compiled { pub lines: Vec<String>, pub files: Vec<OutFile>, pub issues: Vec<Issue> }
pub struct Paths { pub install_dir: String }                           // used to expand lua-init and list file paths

pub fn compile_windows(cfg: &Config, paths: &Paths) -> Compiled;     // one argument per line, for `winws2.exe @file`
pub struct RouterOut { pub vars: Vec<(String, String)>, pub nfqws2_opt: String, pub files: Vec<OutFile>, pub issues: Vec<Issue> }
pub fn compile_router(cfg: &Config) -> RouterOut;

pub struct Imported { pub cfg: Config, pub issues: Vec<Issue> }
pub fn import_conf(text: &str) -> Imported;                           // inverse of compile_windows
pub fn import_args(args: &str) -> Vec<Step>;                          // a strategy string such as "--payload=tls_client_hello --lua-desync=fake:..."

pub fn describe(cfg: &Config, lang: Lang) -> Vec<String>;             // plain-language sentences, one per profile and step

pub struct Preset { pub id: &'static str, pub title: Text, pub plain: Text, pub risk: Risk }
pub fn presets() -> &'static [Preset];
pub fn apply_preset(id: &str, cfg: &mut Config) -> Result<(), ErrorCode>;

pub fn load(dir: &std::path::Path) -> Result<(AppSettings, Config), LoadError>;
pub fn save(dir: &std::path::Path, app: &AppSettings, cfg: &Config) -> Result<(), SaveError>;
```

Rules for the API:

- `validate` and everything in `model` take already-parsed data and do no input or output, except `storage`. Callers pass a path, never a global.
- A missing thing is an ordinary result (`None`), not a panic. `get` of an unknown id returns `None`. `apply_preset` of an unknown id returns an error code and changes nothing.
- No function builds a shell command string. `compile_windows` returns separate arguments, one per line; `compile_router` returns text for a configuration file and the caller writes it with a quoted here-document (section 18).
- `compile_windows(import_conf(x).cfg)` equals `x` after normalisation (comments and blank lines removed, `--name value` forms rewritten as `--name=value`), for every input that `import_conf` reports no issue for.
- `import_conf(compile_windows(c).lines.join("\n"))` equals `c` for every valid configuration (property test, section 9).
- `save` writes a temporary file in the same directory, flushes it, then renames it over `settings.json`. The previous file is copied to `settings.json.bak` first.
- `load` migrates old schemas in memory and returns the migrated pair. It writes nothing; the first `save` writes the new schema after the backup copy.
- Tests get a fresh directory per test: `ZAPRET2_EASY_HOME` points to a temporary directory.

---

## 6. Interface

Native desktop UI, egui. Primitives live in `src/ui/widgets.rs` and are used on every page. A custom element is not written in a page when a primitive exists.

| component          | props                                                                                         |
| ------------------ | --------------------------------------------------------------------------------------------- |
| `Card`             | `title: Option<Text>`, content                                                                |
| `Button`           | `label`, `kind: Primary, Secondary, Danger`, `enabled`                                        |
| `SettingRow`       | `def: &Def`, `value: &mut Option<Value>`, `issues: &[Issue]`, `lang`, `show_flag: bool`      |
| `FlagControl`      | switch for `Kind::Flag` and `Kind::Bool01`, with on and off words                             |
| `IntControl`       | number field with the allowed range shown, `Kind::Int`                                        |
| `ChoiceControl`    | drop-down for `Kind::Choice`, check boxes for `Kind::ChoiceList`                              |
| `PortEditor`       | chips for ports and ranges, `~` as "all except", `*` as "any", for `PortList`                 |
| `CounterEditor`    | counter mode picker (always, never, packet number, data packet number, byte position, sequence, upper sequence) with from and to numbers, for `Counter` |
| `MarkerEditor`     | chips with a picker for `method, host, endhost, sld, endsld, midsld, sniext, extlen`, plus a number and a plus or minus offset, for `Marker` and `Markers`, with a picture of where the split falls in a sample request |
| `ListEditor`       | one row per item with per-item validation, add, remove, for `DomainList`, `IpList`, `Text` lists |
| `PathPicker`       | text field with an exists or missing indicator, for `Path`                                    |
| `StepList`         | ordered steps of a profile with move up, move down, remove, add                               |
| `Badge`            | level, risk or platform label; always text, never color alone                                 |
| `Callout`          | `kind: Info, Warning, Danger`, text                                                           |
| `CodePreview`      | monospace text, copy button, wraps long lines                                                 |
| `SearchBox`        | text, clear button                                                                            |
| `LevelSwitch`      | Basic, Advanced, Expert                                                                       |
| `GlossaryHint`     | term key; shows a short explanation on hover and on keyboard focus                            |

Requirements for every primitive:

- A field is tied to its label. On an error it shows the error text next to it, not only a red border.
- A button is a real button element of the toolkit. Danger is not carried by color alone: the label names the action.
- Interactive elements show focus and have a hit area of at least 24 by 24 points.
- Text comes from parameters. Primitives have no strings of their own.
- There is no showcase page. A primitive no slice uses is not written.

`SettingRow` layout, the same for every setting of Appendix B so a person learns it once:

1. Title (`Def.title`) with badges for risk when it is not `Safe`, and for platform when the setting is not on both.
2. The control for the kind.
3. One sentence of plain explanation (`Def.plain`).
4. A small "More" fold: default value in words, when it is worth changing, what can go wrong (only for `Careful` and `Dangerous`), which other settings it needs or excludes, and a link to the glossary terms used.
5. When `show_flag` is on, the raw option name or router variable in a muted monospace line, so the person can match it with the zapret2 manual.
6. "Reset" returns the setting to unset.

Plain-language rules for every `Text` in `catalog/` (checked by tests where a rule is mechanical):

- `title`: up to 40 characters, sentence case, no option names, no abbreviations without an expansion on first use in the screen.
- `plain`: exactly one sentence, up to 25 words. It says what the person will notice, not how the engine works. Example: "Slows down or blocks nothing, it only adds a text note to the log" is fine; "sets the Lua conntrack counter window" is not.
- A setting that can cut internet access, slow it down, or break some sites says so in `plain` itself (for example "Can break some sites").
- Letters used by the engine ("a", "x", "n", "d", "b", "s", "p") are never shown alone. The counter editor shows words.
- Technical words (DPI, SNI, TLS, TCP, UDP, QUIC, TTL, MSS, IP, IPv4, IPv6, port, domain, hostlist, ipset, payload, profile, flow, window size, checksum, fragment, SYN, RST, ACK, WinDivert, NFQUEUE, blob, Lua, SSID, NLM) have a glossary entry `glossary.<term>` of at most 25 words in both languages. Every screen that shows one of these words in a title or a `plain` sentence wraps the first occurrence in `GlossaryHint`.
- Numbers come with units (seconds, packets, bytes) and a human example where the unit is not obvious.

---

## 7. Entry points (pages)

| page                    | what it does                                                                                         | actions |
| ----------------------- | ---------------------------------------------------------------------------------------------------- | ------- |
| Overview                | shows the program status, the zapret2 version and the service state                                  | restart as administrator |
| Download                | installs the latest zapret2 release with checksum check                                              | download, verify |
| Strategy sweep          | tests a broad set of sites with many strategies and builds a coverage plan                           | run, stop, apply plan |
| Settings (new)          | the catalog screens: Quick setup, Traffic, Methods, Domains and lists, Automation, Windows capture, Router, Logs and debugging, Everything | edit, search, reset, preset |
| Preview (new)           | the generated configuration file, the plain-language description, validation and import              | validate, save, copy, import, run trial |
| Site check              | quick check of a sample of sites with a before and after comparison                                  | check |
| Autostart               | Windows service control                                                                              | install, start, stop, enable, disable |
| Update                  | compares with the latest zapret2 release, backs up, updates                                          | check and update |
| Uninstall               | removes the service, optionally the driver and the folder                                            | uninstall |
| OpenWrt router          | commands and generated router configuration, SSH run for non-interactive steps                       | copy, run over SSH, open terminal |
| Application             | language, theme, tray, export and import of settings, diagnostics, self-update                       | export, import, collect, check updates |

Rules that apply to every page:

- A page that changes the system (download, install, uninstall, service) asks for no confirmation when the action is reversible, and asks with a button whose label names the action when it is not (uninstall, removing files).
- An action takes the target state ("service enabled"), not a toggle. Pressing it twice gives the same result.
- A value from a fixed list (language, theme, level, scan depth, preset id) is checked at the entry. An unknown value is rejected with an error code and changes nothing.
- A long task runs in the background, shows its name in the log panel, and can be stopped. Only one background task runs at a time.
- Every page has an unambiguous state for loading, empty, error and success where they are possible.

---

## 8. Validation

`src/model/validate.rs` and `src/model/grammar.rs`: pure functions, no imports of storage or UI.

```rust
pub enum ErrorCode {
    Required, TooLong, NotInteger, OutOfRange, BadPort, BadIcmp, BadIpProto, BadCounter,
    BadMarker, BadHex, BadIdent, BadBlob, BadDomain, BadAddress, BadPath, BadChoice,
    BadTimeouts, BadAutoTtl, BadName, DuplicateName, UnknownId, UnknownTemplate,
    TemplateCycle, MissingRequired, Conflict, NotForTarget, ControlCharacter, ContainsSpace,
}

pub fn validate(def: &Def, raw: &str) -> Result<Value, ErrorCode>;
```

Check order is fixed. The first rule that fails decides the error:

1. `ControlCharacter`: any character below U+0020 except `\t`, or U+007F, in any text value. This rule applies to every kind.
2. `ContainsSpace`: a space inside a value, for every kind. The engine reads one argument per line of the configuration file and the quoting rules for spaces are not part of this contract, so no setting takes a value with a space. A path with a space, such as `C:\Program Files`, is rejected for the install folder too, and list items are separated by commas or new lines in the UI, never by spaces.
3. `Required`: empty value for a kind that needs one (everything except `Flag`).
4. `TooLong`: more than the limit of the kind, counted in Unicode code points, not bytes.
5. The grammar of the kind, below.
6. Relations between settings (`MissingRequired`, `Conflict`, `NotForTarget`) are checked only by `validate_config`, never by `validate`.

Grammar of each kind. `ws` means optional spaces around separators, which are removed.

| kind          | accepted form                                                                                                 | error |
| ------------- | ------------------------------------------------------------------------------------------------------------- | ----- |
| `Flag`        | no value                                                                                                      | none  |
| `Bool01`      | exactly `0` or `1`                                                                                            | `BadChoice` |
| `Int`         | ASCII digits with an optional leading `-` for kinds whose minimum is negative, no leading zeros except `0`, within `min..=max` | `NotInteger`, `OutOfRange` |
| `PortList`    | comma list of items; item is `*`, `N`, `N-M`, each optionally prefixed by `~`; `N` and `M` in 1..=65535; `N <= M` | `BadPort` |
| `IcmpList`    | comma list of `*`, `T`, or `T:C`; `T` and `C` in 0..=255                                                      | `BadIcmp` |
| `IpProtoList` | comma list of `*` or numbers 0..=255                                                                          | `BadIpProto` |
| `Counter`     | `a` or `x` alone, or a range built from `mX`, `mX-mY`, `mX<mY`, `-mY`, `<mY`, `mX-` where `m` is one of `n d b s p` and `X`, `Y` are non-negative integers, `X <= Y` when both exist | `BadCounter` |
| `Marker`      | an absolute number (positive or negative), or a relative name `method host endhost sld endsld midsld sniext extlen`, optionally followed by `+N` or `-N` | `BadMarker` |
| `Markers`     | comma list of `Marker`; duplicates are allowed in input and removed in output                                | `BadMarker` |
| `Hex`         | `0x` then an even number of hexadecimal digits, at most 4096 digits                                           | `BadHex` |
| `Ident`       | `[A-Za-z_][A-Za-z0-9_]*`, at most 64 characters, not a Lua reserved word (`and break do else elseif end false for function goto if in local nil not or repeat return then true until while`) | `BadIdent` |
| `BlobSpec`    | `Ident`, then `:`, then either `0x...` hex, or `@path`, or `+N@path` (offset N)                               | `BadBlob` |
| `DomainList`  | one domain per item; item may start with `^` and `!` in any order, then a domain of labels `[a-z0-9-]` of 1 to 63 characters, no leading or trailing `-`, at most 253 characters total, at least two labels unless it is a top-level suffix the user explicitly typed; lower-cased; `#` starts a comment | `BadDomain` |
| `IpList`      | comma list of IPv4 or IPv6 addresses or `address/prefix`; prefix 0..=32 for IPv4, 0..=128 for IPv6; the address is parsed by the standard library | `BadAddress` |
| `Timeouts`    | `S:E:F` or `S:E:F:U`, each a non-negative integer of at most 86400                                            | `BadTimeouts` |
| `AutoTtl`     | `delta,min-max`: `delta` an integer in -255..=255, `min <= max` in 1..=255                                    | `BadAutoTtl` |
| `IfIndex`     | `N` or `N.M`, both ASCII digits, each at most 6 digits                                                        | `NotInteger` |
| `Action`      | no value is stored                                                                                            | none  |
| `Path`        | not empty, no double quote and no vertical bar; when `must_exist` the file is checked by the caller on the computer, never by `validate` | `BadPath` |
| `Choice`      | exactly one of the listed values                                                                              | `BadChoice` |
| `ChoiceList`  | comma list, each item one of the listed values, no duplicates                                                 | `BadChoice` |
| `Text`        | any text without control characters, up to the kind's `max`                                                   | `TooLong` |
| `Raw`         | text without control characters, up to 1024 characters                                                        | `TooLong` |

Rules that apply to any project:

- Functions return an error code, not text. Texts live in the dictionary under `error.<code>` (section 17).
- A non-string where a text is expected is an empty value: required settings give `Required`, optional ones are treated as unset.
- Length is counted in Unicode code points.
- Line breaks `\r\n` and `\r` become `\n` before counting length and before saving.
- Edge spaces are trimmed from names and values; text inside a `Text` or `Raw` value keeps interior spaces.
- Every field has a maximum: lists are limited to 1000 items, a domain list to 5000 items, a profile to 200 steps, a configuration to 100 profiles and 50 templates.
- Checking by interface limits (a text field length limit) does not replace this check.

Relations checked by `validate_config` (the same function for both targets, `NotForTarget` names the setting that does not exist for `target`):

- `requires` of a `Def`: if the setting is set and one of its required ids is not set, `MissingRequired` names both.
- `conflicts`: both set gives `Conflict`.
- A profile that imports a missing template gives `UnknownTemplate`; a template that imports itself directly or through others gives `TemplateCycle`.
- An autohostlist file on both a template and a profile that imports it gives `Conflict` (the manual forbids replacing an automatic list).
- A step that uses a function argument for the wrong function gives `UnknownId`.

---

## 9. Tests

Goal: tests catch the breakage of any criterion and of any known class of bug. A red test means a bug in the code.

Principles:

1. Tests are derived from the acceptance criteria of a slice, not from finished code. The criteria are written in section 15 before the code. A test encodes a criterion, it does not repeat the implementation.
2. A red test is fixed by fixing the code. A test is not deleted, weakened or skipped (`#[ignore]`, `todo!`, `unimplemented!` are forbidden by lint). If the criterion itself is wrong, that is a `CONTRACT GAP` and the owner changes the criterion.
3. A bug found by review, by hand or in use: first a failing test with `BUG-<n>` in its name, then the fix. The test stays forever. An example found by a property test is added as a row to the case table.
4. Forbidden kind of test: "saved and checked that it was saved". Such a test is green on broken validation. Every criterion that rejects has a test that rejects.
5. Traceability. A criterion id is built from the slice label in the heading of section 15 and the item number: `S6.2`, `S0A.5`, `SL.3`. The id is part of the test name: `fn s6_2_rejects_duplicate_ids()` or `fn s6_2_...`. `criteria` looks for it case-insensitively, with `.`, `_` or nothing as separator, and fails if a criterion has no test in `src/` (in `#[cfg(test)]` modules), `tests/` or `tests/e2e/`. A mark at the end of an item: `(manual)` means a human check, `(CI: job)` means a check by the named CI job.
6. Test names, variables and comments are in English (section 11).

Levels:

| level       | where                         | what it checks                                                                   | run             |
| ----------- | ----------------------------- | -------------------------------------------------------------------------------- | --------------- |
| unit        | `#[cfg(test)]` in `src/`      | pure logic: grammar, validation, domains, plan building, explanations           | `gate`          |
| integration | `tests/`                      | catalog, compiler, importer, storage on a temporary directory, preset application | `gate`          |
| property    | `tests/`, `proptest`          | invariants on random input                                                        | `gate`          |
| golden      | `tests/fixtures/golden`       | compiler output for named scenarios, compared byte for byte                      | `gate`          |
| e2e         | `tests/e2e/`                  | the built binary: `--version`, settings file migration, `--dry-run` of a generated file when the engine is present | CI, `gate-full` |
| dryrun      | CI job                        | the generated configurations accepted by the real `winws2.exe --dry-run`         | CI              |
| load        | `tests/e2e/` (slice E)        | the performance budget of section 1                                              | CI              |
| mutation    | `mut`                         | quality of tests of the pure modules                                             | CI on PR        |

Isolation:

- Storage in tests is a temporary directory, set through `ZAPRET2_EASY_HOME`. The real settings file is never touched.
- Anything that starts a process (PowerShell, `curl.exe`, `winws2.exe`, `ssh`) is behind a trait or a function pointer in `runner.rs` and `sweep.rs` and is replaced in tests. Tests do not use the network.
- Time and random numbers are passed in or not used. Test order does not matter.

Catalog tests (slice 6), all of them run on the full catalog:

- Ids are unique. Flags are unique. Router variables are unique.
- Every `requires` and `conflicts` id exists.
- `title` and `plain` are non-empty in both languages. `title` is at most 40 characters. `plain` is one sentence (exactly one of `.`, `!`, `?` at the very end) of at most 25 words in each language.
- A `Choice` default is one of its choices. An `Int` default is inside its range. A `Counter`, `PortList` and other kinds with a default pass `validate`.
- Every flag and variable of `tests/fixtures/manual-options.txt` is either in the catalog or in Appendix C. A line of the fixture is a flag such as `--filter-tcp`, a function argument such as `fake:blob`, or a router variable such as `MODE_FILTER`. The fixture is regenerated by hand when `ZAPRET2_PINNED` changes.

Invariants for property tests:

- `validate(def, s)` never panics for any string and any `Def`, and an `Ok` result serialised again validates to the same value.
- `import_conf(compile_windows(c))` equals `c` for every configuration `c` that `validate_config` accepts. Configurations are generated from the catalog by choosing valid values per kind.
- `compile_windows` of a valid configuration never produces a line with a control character or a line that starts without `--` or `@` (except values continued by design, which are not produced: one argument per line).
- `describe` returns at least one sentence per profile, and no sentence contains a string that starts with `--`.
- `search("", lang, level)` returns every setting at or below `level`; `search(q, ...)` never panics; results for the title of a setting include that setting.
- `normalize_domain(d)` of a valid output is itself (idempotent). `clean` never returns more than the limit.
- `marker positions` of the sample request used by `MarkerEditor` are strictly inside the request for every marker the grammar accepts with a small offset.

Coverage:

- `cov` is part of `gate`. Thresholds: 100% of lines, branches and functions for the pure modules (`model/validate.rs`, `model/grammar.rs`, `model/compile_*.rs`, `model/import.rs`, `model/describe.rs`, `domains.rs`, `explain.rs`, the plan code of `sweep.rs`); at least 90% for the rest. UI pages are covered by e2e and manual criteria.
- A line without coverage is allowed only with a tool marker and a comment with the reason. Review checks each such case.
- Coverage shows that a line ran, not that behaviour is checked. Behaviour is checked by traceability and mutation.

Mutation:

- `mut` mutates the pure modules. Threshold 80%. A surviving mutant means a weak test: add a test, do not lower the threshold.

Dictionaries and localization:

- Until slice L the dictionary tests check that every `t!` pair and every `Text` has both languages non-empty and the same set of `{placeholders}`. Letters of non-Latin alphabets outside `Text` and `t!` arguments do not exist in code; a test scans `src/` for them (comments are in English).

E2E:

- The built binary starts with `ZAPRET2_EASY_HOME` pointing to a temporary directory. Scenarios are named by criteria ids. Scenarios that need the engine skip themselves with an explicit message when `winws2.exe` is not on the machine; the CI job `dryrun` provides it.

---

## 10. Checks and the gate

Tasks from the table in section 2.

- `gate` = `fmt`, `lint`, `types`, `docs`, `criteria`, `cov`. Before slice 0B, `gate` = `fmt`, `lint`, `types`, `test`.
- `gate-full` = `gate`, `build`, `e2e`.
- CI also runs `audit`, `secrets`, `mut`, `dryrun`.

A red `gate` means the slice is not closed. Fixes are made in the same session. A slice is closed by a green CI (section 20).

What each task catches:

- `fmt`: formatting differences, including documents;
- `lint`: dead code, unsafe constructs (section 18), `#[ignore]`, `todo!`, `unimplemented!`, `dbg!`, `TODO`, `FIXME` and "not implemented" stubs;
- `types`: types and compilation without running, warnings as errors;
- `docs`: filled placeholders, present documents and translations, their freshness (section 17);
- `criteria`: every acceptance criterion has a test (section 9);
- `cov`: criteria tests and coverage thresholds;
- `e2e`: behaviour of the built binary;
- `mut`: tests of the pure modules notice broken code;
- `audit`, `secrets`: vulnerable dependencies and secrets.

Git hooks (task `hooks`):

| hook       | what it runs                        |
| ---------- | ----------------------------------- |
| pre-commit | `fmt` and `lint` on changed files   |
| commit-msg | `commit` with the format of section 11 |
| pre-push   | `gate`                              |

Hooks give fast feedback. The mandatory barrier is CI: skipping hooks (`--no-verify`) does not bypass it.

---

## 11. Text convention

Code, comments, commits, test names, messages to the console and log: in English. UI text lives only as `Text { ru, en }` in `catalog/` or as arguments of `t!(state, "ru", "en")` in `ui/` (section 17). Letters of non-Latin alphabets outside those two places do not exist; a test checks it.

`tech.md` is written in the source language from the parameter table (English). Public documents are in English.

Commits follow Conventional Commits in a fixed format:

```
type(scope): summary
```

- `type` is one of `feat|fix|test|refactor|chore|docs`;
- `scope`: lowercase Latin letters, digits and hyphen;
- `summary` in the imperative, lowercase first letter, no period, up to 50 characters;
- the body only explains why, not what;
- commit in small steps while working, not one commit at the end. Each commit passes `types` where possible.

Examples: `feat(catalog): add filter options of profiles`, `test(grammar): cover counter ranges`. Service commits `Merge ...` and `Revert "..."` are not checked.

Writing rules for all prose of the project (commits, comments, README): active voice, concrete words instead of general phrases, no filler openings, no long dashes, no intensifying adverbs. A comment explains the reason for a decision and does not retell the line next to it. Commented-out code is not left in.

Before writing the README read [https://docs.github.com/en](https://docs.github.com/en), [https://github.com/matiassingers/awesome-readme](https://github.com/matiassingers/awesome-readme), [https://www.makeareadme.com/](https://www.makeareadme.com/).

---

## 12. Definition of Done

### Of one slice

1. The acceptance criteria of the slice in section 15 are met. Screens and scenarios of the slice are checked by hand in the program, in both languages and both themes.
2. Tests are written from the criteria, `gate` is green, `criteria` names no criterion without a test.
3. Every new setting that the slice implements appears on its screen with the row layout of section 6, has both languages, and appears in the preview.
4. Every new visible string exists in both languages with the same placeholders.
5. There are no new files, abstractions or dependencies beyond those described in this file.
6. There is no dead code, no stubs, no `TODO` or `FIXME`: no unused exports, widgets, styles or catalog rows.
7. Review per section 16 is done in a separate session, blocking findings are fixed, the rest are given to the owner.
8. Commits follow section 11.
9. CI is green on the slice branch.
10. `tech.md` is unchanged (a contract change goes separately through section 13).

### Of the whole product

The product is accepted when all slices of section 15 are closed and the criteria of slice R are met: the functions of section 1 work, the non-functional requirements are confirmed by measurements, the upgrade from the previous release and the restore from a backup are checked, the threat model of section 18 is passed, documents and translations are complete and proofread, and the release candidate has run for its trial period with no blocking defects.

---

## 13. CONTRACT GAP

A field, type, function, route or file is missing: work stops. Output the block and wait for an answer:

```
CONTRACT GAP
What is needed: <field/type/function>
Why: <which acceptance criterion cannot be met without it>
Proposed form: <exact signature or setting row with its kind>
What I do meanwhile: <local stub inside my slice / waiting>
```

Do not write code with an invented type. Do not extend the catalog, the configuration model, the API of section 5 or the primitive set yourself.

The contract also includes: the list of languages, names of environment variables, task names, the `Localization` mode, the folder tree of section 3, the dependency list of section 2, the non-functional requirements of section 1, every id, flag, variable and default in Appendix B. A new dictionary key is not a contract change: a slice adds keys itself, in both languages.

An upstream zapret2 option that appears after `ZAPRET2_PINNED` and is not in Appendix B is a `CONTRACT GAP` with the row proposed in the format of Appendix B.

---

## 14. Session rules

- Think before code: name assumptions, ask when unclear, show options instead of choosing silently.
- Simplicity: no features beyond what was asked, no abstractions for one-time code, no handling of errors that cannot happen. Real operating failures (no disk space, a locked or damaged settings file, no administrator rights, a busy driver) belong to slice E and are handled there by its criteria.
- Surgical edits: do not improve or refactor working code next to the task. Every changed line follows from the current task.
- One slice per session. Do not roll out the whole application at once.
- Review is a second session in a fresh context, after the slice is ready, not in the message that wrote the code.
- A red test means a bug in the code. Do not delete, weaken or skip a test. A test contradicting a criterion is a `CONTRACT GAP`.
- Read only `tech.md`, ignore translations.
- Write visible text as a `Text` pair or a `t!` pair, both languages at once. Translations of documents are made in slice L and not earlier.
- A finished product leaves no stubs behind: `TODO`, `FIXME`, temporary workarounds and commented-out code do not enter a slice.
- Never run the engine with user data in a way that changes the user's network without the user pressing a button that names the action. Tests never start `winws2.exe` with interception.

---

## 15. Stages and slices

The order is strict, top to bottom. One slice per session. A slice is closed when the Definition of Done of section 12 is met. A slice is vertical: from the data to the screen or the command. Half a slice is not closed.

The product is a finished product, so there are no temporary slices: every function of section 1 is brought to the end in its own slice, and what makes the product operable has its own slices E, D, L, R.

The program already exists at v0.3.0. Slices 1 to 5 describe behaviour that exists and must be kept; their criteria are the regression net, and slice 0A moves the code to the tree of section 3 without changing that behaviour. Slices 6 to 16 are new.

Stages:

1. **Scaffold.** Slices 0A and 0B. No features until the scaffold criteria are green.
2. **Core (existing behaviour).** Slices 1 to 5.
3. **Settings catalog (new).** Slices 6 to 16.
4. **Operational readiness.** Slice E.
5. **Documentation.** Slice D (in the source language).
6. **Localization.** Slice L (documents in all languages, proofreading).
7. **Release and acceptance.** Slice R.

Criteria ids. A slice heading is `### Slice <label>: name`, the label is digits and capital Latin letters (`0A`, `3`, `E`). The criterion id is `S<label>.<item number>`.

Slice format: **Files**, **What it does**, **Acceptance criteria** (numbered), **Tests** (file to criteria, case tables), **Do not**. At the end of an item a mark `(manual)` or `(CI: job)` may stand.

Catalog slices 9 to 15 use the same two shared criteria (replace `B.n` by the parts the slice owns):

- `catalog_matches_spec`: a test reads Appendix B of `tech.md`, parses every table row of the parts the slice owns, and checks that the catalog has the same id, option, kind, default, level, risk and platform, and that the English `title` and `plain` are equal to the row text. The Russian text is free but must exist.
- `fixture_covered`: every line of `tests/fixtures/manual-options.txt` tagged with the parts of the slice is in the catalog or in Appendix C.

---

### Slice 0A: baseline

**Files:** the whole tree of section 3 as empty or minimal modules, `Cargo.toml`, `rust-toolchain.toml`, `justfile`, `deny.toml`, `src/settings.rs`, `src/model/storage.rs`, `src/model/mod.rs`, `src/catalog/mod.rs`, `src/i18n.rs`, `src/ui/widgets.rs`, `tests/helpers/`, `tests/fixtures/old-settings/`.

**What it does:**

- Moves the code of v0.3.0 into the tree of section 3 without changing behaviour. Splits `app.rs` into `ui/` pages.
- Adds the types of section 4 and the API signatures of section 5 with the behaviour needed by this slice; the rest returns empty results and is filled by later slices.
- Storage: directory resolution through `ZAPRET2_EASY_HOME`, atomic save, `.bak` copy, schema 2, migration from schema 1 into the `legacy` field.
- The language mechanism: `Text`, `t!`, `Lang`, the phrase table for scripts.
- All primitives of section 6, with their pure parts (counter model, marker model, port chips model) separated from drawing and unit-tested.
- Lint rules of section 18 and the ban on `todo!`, `dbg!`, `#[ignore]`, `TODO`, `FIXME`.
- `--version` flag.

**Acceptance criteria:**

1. `gate` is green on the moved code. (CI: gate)
2. The program starts and shows the Overview page; every page of v0.3.0 still opens and works. (manual)
3. `--version` prints the program version and the settings schema version, writes nothing, exits with 0. `--help` prints the usage and exits with 0. Any other unknown flag exits with 2 and a message on stderr.
4. Storage: a new directory gets `settings.json` with schema 2 and defaults after the first save. The fixture files of v0.2.0 and v0.3.0 open with every field preserved (`legacy` holds the strategy fields). A file with `schema` above 2 is not opened, the error names the version, and the file is not changed.
5. `save` is atomic and keeps a backup: a failure injected between writing the temporary file and the rename leaves the old file intact; after a successful save `settings.json.bak` holds the previous content.
6. `ZAPRET2_EASY_HOME` overrides the default directory; without it the default of section 2 is used.
7. The types of section 4 and the API of section 5 compile; `catalog::get("nope")` is `None`; `apply_preset("nope", ..)` returns `BadChoice` and changes nothing.
8. Dictionary: every `t!` pair and every `Text` has both languages non-empty and the same placeholders; no non-Latin letters exist in `src/` outside those two places.
9. Lint rules: the scan test finds `todo!`, `unimplemented!`, `dbg!`, `#[ignore]`, `TODO`, `FIXME` and a `Command::new` outside `runner.rs`, `sweep.rs`, `tray.rs` on fixtures with violations, and finds nothing in `src/`.
10. Primitives: the counter model, the marker model and the port chips model round-trip: `parse(format(x)) == x` for each valid example of section 8; invalid input is rejected with the error code of section 8.
11. Install folder validation rejects a path with a space with `ContainsSpace` and accepts `C:\zapret2`.
12. Contrast: in both themes every text and background pair used by the palette has a ratio of at least 4.5 to 1 and every control border against its background at least 3 to 1 (pure function test of `theme.rs`).

**Tests:** one file per module (`storage`, `i18n`, `lint_rules`, `widgets_models`, `version`), criteria 3 to 11 in order. Case tables are written inside the tests.

**Do not:** new features, the catalog rows, the settings screens, the compiler.

---

### Slice 0B: check infrastructure

**Files:** `src/bin/check-docs.rs`, `src/bin/check-criteria.rs`, `src/bin/check-commit-msg.rs`, `justfile`, `lefthook.yml`, `.github/workflows/ci.yml`, `.github/dependabot.yml`, `tests/e2e/smoke.rs`.

**What it does:**

- The three checkers, each exposing a pure function and running as a command with exit code 1 on failure.
- Tasks `cov`, `docs`, `criteria`, `commit`, `e2e`, `gate-full`, `mut`, `audit`, `secrets`, `hooks`.
- Configs for coverage thresholds, mutation testing, git hooks; CI files of section 20 including a `scripts` job that parses every generated PowerShell script with the PowerShell parser.

**Acceptance criteria:**

1. `criteria` reads section 15, builds ids by the rule of section 9, reports every id without a test and exits with 1. Items marked `(manual)` and `(CI: ...)` at the end are skipped.
2. `docs` reads the mode from the `Localization` line of `tech.md`. A value other than `deferred` and `enabled` is an error. In every mode `docs` exits with 1 when `tech.md` contains two opening braces in a row or a line that starts with the word `TEMPLATE` and a colon. In mode `enabled` it also exits with 1 for: a missing translation, a stale hash in a translation header, a different heading structure, a different number of code blocks, a different version line.
3. `commit` accepts `feat(catalog): add filter rows` and `Merge branch 'x'`. It rejects: unknown `type`, missing `scope`, a capital first letter, a trailing period, a summary of 51 characters, an empty line.
4. Coverage thresholds are configured and `mut` passes with threshold 80%. (CI: mut)
5. The built binary starts and answers `--version` with exit code 0.
6. Hooks block a commit with a bad message and a push with a red gate. (manual)
7. CI runs on pull requests and on pushes to the main branch and contains the jobs of section 20. (CI: gate)
8. `docs` is green for `tech.md`. (CI: gate)
9. The `scripts` job parses every PowerShell script that `cmds.rs` can produce, in both languages, with `[System.Management.Automation.Language.Parser]::ParseInput`, and fails on a syntax error. (CI: scripts)

**Tests:** `criteria`, `docs`, `commit-msg` each with their own tests by case tables (a separate case for every condition of criterion 2 and for the normalisation of `\r\n` before hashing); criterion 5 in `e2e`.

**Do not:** checks of the project documents (slice D), deployment, a matrix of compiler versions.

---

### Slice 1: install, verify and update zapret2

**Files:** `src/cmds.rs`, `src/ui/page_download.rs`, `src/ui/page_update.rs`, `src/ui/page_remove.rs`, `src/ui/page_overview.rs`.

**What it does:** installs the latest release of `bol-van/zapret2` into the install folder, verifies every file against the release `sha256sum.txt`, writes the version, updates with a backup, and uninstalls. Only the repository `bol-van/zapret2` is used. The scripts are PowerShell run through `-File`.

**Acceptance criteria:**

1. No generated script contains the text `zapret-win-bundle` or any repository other than `bol-van/zapret2`.
2. The latest tag is read from the GitHub API; if that fails, from the redirect of `releases/latest`; if both fail, the script stops with a clear message and installs nothing.
3. The script downloads `zapret2-<tag>.zip` and `sha256sum.txt`, compares the SHA-256 of every listed file that exists in the archive, and installs nothing when any hash differs or when zero files were compared.
4. The script checks that `binaries\windows-x86_64\winws2.exe`, `WinDivert64.sys`, `WinDivert.dll`, `cygwin1.dll`, `lua\zapret-lib.lua`, `lua\zapret-antidpi.lua` exist before copying.
5. The script refuses a 32-bit Windows with a clear message.
6. After installing, `.version` holds the tag; `probe` reports `installed`, `conf`, `service` and `version`, and the pages show them.
7. Update with the same tag changes nothing and says so. With a new tag it stops the service if running, copies `binaries\windows-x86_64`, `lua` and `files` into `backup-<timestamp>`, copies the new files, keeps `guide.conf` and list files, writes the tag, and restarts the service only if it was running.
8. Uninstall stops and deletes the service, reports when the service stays after deletion and a restart is needed, removes the drivers `WinDivert` and `WinDivert14` only when asked, deletes the folder only when asked.
9. The English version of every script has no Russian letters left (test over all scripts).
10. The install folder is validated with section 8 (no spaces) before any script is generated.
11. A mismatching hash in a real download is detected. (manual)

**Tests:** `scripts` (criteria 1, 3 to 10 by text checks of the generated scripts), the checksum comparison logic as a pure function over the real `sha256sum.txt` format (criterion 3, including a line with `*` before the path, a path with the archive folder prefix, an empty file, a missing file).

**Do not:** use another source, ship the engine inside the program, install anything outside the install folder except the service and driver.

---

### Slice 2: strategy sweep and coverage plan

**Files:** `src/sweep.rs`, `src/domains.rs`, `src/explain.rs`, `src/ui/page_sweep.rs`.

**What it does:** tests many strategies from the zapret2 catalog against a broad set of sites with the real `winws2.exe` and `curl.exe`, then builds a plan: one main strategy for all traffic and up to four extra strategies, each for the few domains the main one does not open. The default site set is broad (about 50 services in many categories), not YouTube and Discord only. The result of applying a plan is profiles in the configuration (slice 7).

**Acceptance criteria:**

1. The number of candidates grows with depth (very quick < quick < standard < full), and there are no duplicate candidates at any depth.
2. The default site set has at least 40 valid, unique domains from different categories; the sample for the site check spreads over the whole list.
3. The baseline (no bypass) is measured first. A site that opens without bypass is never counted as unblocked by a strategy, and a strategy that breaks it is penalised.
4. The main strategy is the one with the highest score `unblocked - 2 * broken`, ties go to the shorter strategy. Up to four extra strategies cover the rest, each with the domains only it opens. Domains no strategy opens are listed as not unblocked.
5. When every blocked site is unblocked with nothing broken, depths below full stop early.
6. The running `winws2` service is stopped for the sweep and started again afterwards, also after a stop request.
7. Five failed starts of `winws2` in a row end the sweep with a message about administrator rights and files.
8. The QUIC test runs only when `curl.exe` reports HTTP/3 support; otherwise the standard QUIC rule of `config.default` is offered and marked untested.
9. Applying the plan creates, in the configuration, one profile per extra strategy before the main profile, each limited to its domains, the main profile for all HTTPS traffic with no domain list, and a QUIC profile when chosen.
10. Every strategy in the results has a plain-language description (`explain.rs`) in both languages.
11. A real sweep on a network with a blocked site finds a strategy. (manual)

**Tests:** `sweep` (criteria 1 to 5 and 7 on a fake process runner, case tables for the plan), `domains` (2), `explain` (10), criterion 9 in `plan_to_config`.

**Do not:** keep named user profiles, run the sweep without a button press, change the network outside the sweep, test sites with logins.

---

### Slice 3: service and tray

**Files:** `src/cmds.rs`, `src/tray.rs`, `src/ui/page_service.rs`.

**What it does:** installs the Windows service `winws2` that runs `winws2.exe @<install>\guide.conf`, starts and stops it, switches its start type, and offers the same actions in the tray menu.

**Acceptance criteria:**

1. The service is created with the binary path `"<exe>" @"<conf>"`, start type automatic, and started; an existing service of the same name is replaced.
2. Start is enabled only when the service is stopped, stop only when running, the start-type buttons only when the service exists (pure function `service_actions(status)`).
3. Stop keeps the autostart; disabling autostart does not stop a running service.
4. The tray menu has show, start, stop, quit; closing the window with the tray option on hides the window and the process stays; quit really exits.
5. If the tray cannot be created, the option switches off and the log explains why.
6. The tray feature is optional: the program builds and runs without it. (CI: build)

**Tests:** `service_actions` table, script text checks, tray command mapping.

**Do not:** run the engine outside the service except the trial run, ask for a password.

---

### Slice 4: site check and diagnostics

**Files:** `src/cmds.rs`, `src/parse.rs`, `src/ui/page_check.rs`, `src/ui/page_app.rs`.

**What it does:** checks a sample of sites with `curl.exe` and compares with the previous run; collects a diagnostics text file.

**Acceptance criteria:**

1. The check script prints one `CHECK|domain|ok|ms|code` line per site; `parse_check` accepts that and rejects anything else.
2. The page shows each site with its time or "unreachable" in words, and what it was in the previous run.
3. Unreachable sites can be sent to the sweep list with one button.
4. The diagnostics report contains: program and schema version, Windows version and build, administrator rights, service state, driver state, running `winws2` processes, the SHA-256 of `winws2.exe`, `guide.conf`, the count of domains, the application log.
5. The diagnostics report contains no token, password or SSH key: a test puts sentinel strings into settings and into the log and finds neither in the generated script's output template.
6. The report is saved to the user's Documents folder with a time stamp in the name and the page offers to show it in the folder.

**Tests:** `parse`, script text checks, the sentinel test.

**Do not:** upload the report anywhere, check more than 16 sites per run.

---

### Slice 5: application settings and self-update

**Files:** `src/settings.rs`, `src/ui/page_app.rs`, `src/cmds.rs`.

**What it does:** language, theme, tray option, export and import of the settings file, self-update from the latest release of `FlexEbat/zapret2-easy`.

**Acceptance criteria:**

1. Language and theme apply at once and are saved; an unknown value in the file falls back to the default and is reported.
2. Export writes the settings file to the chosen path; import reads a file, rejects a file with a newer schema, an invalid file or a file with control characters in a value, and changes nothing on rejection.
3. Self-update compares version numbers by their numeric parts (`v0.10.0` is newer than `v0.9.0`).
4. Self-update downloads `zapret2-easy.exe` next to the running program, refuses a file under 100000 bytes, and replaces the program only after it exits.
5. (new) Self-update also downloads `SHA256SUMS` from the same release and refuses the file when its hash is missing or differs; it removes the downloaded file and does not restart.
6. The release workflow publishes `SHA256SUMS` for the `.exe`. (CI: release)

**Tests:** version compare table, import rejection table, script text checks.

**Do not:** update silently, update from any other repository, check for updates without a button press.

---

### Slice 6: catalog and validation core

**Files:** `src/catalog/mod.rs`, `src/catalog/texts.rs`, `src/model/grammar.rs`, `src/model/validate.rs`, `tests/fixtures/manual-options.txt`, `tests/helpers/spec.rs`.

**What it does:** implements `all`, `get`, `by_flag`, `by_var`, `search`, `glossary`; the grammar of every kind of section 8 and `validate`; the glossary terms of section 6; the fixture of manual options with part tags `B.1` to `B.13`; the helper that parses the tables of Appendix B from `tech.md`.

**Acceptance criteria:**

1. Grammar cases for every row of the table in section 8: at least one accepted and one rejected example per kind, edge values (`0`, `65535`, `65536`, `-0`, leading zeros), Unicode digits rejected, the Lua reserved words rejected as identifiers.
2. The check order of section 8: an input that breaks several rules gives the first rule's error.
3. Length is counted in code points: 40 and 41 emoji for the name limit.
4. `search` finds a setting by words of its title in both languages, by a synonym, by its option name with and without the leading dashes, and by id; results respect the level (Basic sees only Basic); an empty query returns all settings of the level; the order is stable.
5. `glossary` returns both languages for every term listed in section 6 and `None` for others.
6. The catalog invariants of section 9 hold for every row present.
7. The Appendix B parser reads every table row of `tech.md` and fails with the row text on a malformed row.
8. Control characters and spaces are rejected for every kind with the right code.

**Tests:** `grammar`, `validate`, `search`, `glossary`, `catalog_invariants`, `spec_parser`.

**Do not:** settings rows (slices 9 to 15), UI.

---

### Slice 7: compiler, importer, migration

**Files:** `src/model/compile_win.rs`, `src/model/import.rs`, `src/model/mod.rs`, `src/model/storage.rs`, `tests/fixtures/golden/`.

**What it does:** turns a `Config` into the lines of a `winws2` configuration file and back; runs the schema 1 to 2 conversion.

**Acceptance criteria:**

1. Output order: the global settings in the order of Appendix B, then `--lua-init` lines, then `--blob` lines, then the profiles, each profile after the previous one separated by `--new`.
2. A profile is written as: `--new` (not for the first), `--name`, then its filters in Appendix B order, then its steps in their order. A skipped profile writes `--skip`. A template writes `--template=<name>`. Imports write `--import=<name>` before the profile's own lines.
3. Form of values: a flag as `--name`, `Bool01` as `--name=0` or `--name=1`, an `Int` in decimal, lists joined by `,`, one argument per line, no line with a space or a control character.
4. A desync step is written `--lua-desync=<func>[:arg[=value]]...` with the arguments in the order given; `%` and `#` at the start of a value and `:` inside it are escaped with a backslash.
5. The golden scenarios compile to the stored files byte for byte: the manual's multi-profile example, the manual's "typical instance invocation" example, the `config.default` sample, a template and import example, an empty configuration.
6. `import_conf` reads every golden file back to an equal `Config`; a line it does not recognise becomes `Step::Raw` inside a profile or `Config.unknown` before the first profile, and is written back unchanged; blank lines are ignored; a leading `@file` line is an issue.
7. `import_args` reads strategy strings of v0.3.0 (such as `--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld`) into steps.
8. Round trip property of section 9.
9. `validate_config` implements the relations of section 8, with a test per relation.
10. The migration of section 4.3 turns a v0.3.0 fixture with a main strategy, two extra strategies, a QUIC strategy and a domain list into the expected profiles; `legacy` becomes `None` only after the backup copy exists.
11. The golden files are accepted by the real `winws2.exe --dry-run` of the pinned release. (CI: dryrun)

**Tests:** `compile`, `import`, `roundtrip` (property), `migration`, `relations`.

**Do not:** UI, new settings rows, quoting rules for spaces.

---

### Slice 8: settings screens

**Files:** `src/ui/page_settings.rs`, `src/ui/widgets.rs`, `src/ui/mod.rs`.

**What it does:** the Settings page: a left list of screens (Quick setup, Traffic, Methods, Domains and lists, Automation, Windows capture, Router, Logs and debugging, Everything), a search box, a level switch, and the rows of section 6 drawn from the catalog. The screens fill with rows as slices 9 to 15 add them.

**Acceptance criteria:**

1. The page lists the screens above; each screen shows the catalog rows of its groups (table below) at or below the chosen level.
2. The level defaults to Basic, is saved, and a setting set at a higher level than the current one stays visible with a note "set at Advanced level" so nothing is hidden.
3. Search shows results across all screens, highlights the matching words, and works in both languages; an empty result shows a message and not an empty screen.
4. `SettingRow` shows title, control, plain sentence, the fold with the details, the badges, and the optional option name (`show_flags`); "Reset" unsets the setting.
5. An invalid value shows the error text of `error.<code>` next to the control, keeps what the user typed, and does not change the configuration.
6. A setting with a `requires` that is not met is shown with a note naming the missing setting and a button that opens it; it is not hidden and not silently ignored.
7. A setting that does not exist for the current target (a router-only option while the target is Windows) is shown dimmed with the reason when it is reached by search, otherwise hidden.
8. Every control is reachable and usable with the keyboard only. (manual)
9. At 200% scale and at a window width of 900 pixels nothing is cut off. (manual)

Screens and their groups:

| screen              | groups                                                    |
| ------------------- | --------------------------------------------------------- |
| Quick setup         | presets (slice 16), the Basic settings of every group     |
| Traffic             | Profiles, Filters, Ranges                                 |
| Methods             | Methods, Fooling, Packet, Fragmentation                   |
| Domains and lists   | Lists, AutoList, Cache, Server                            |
| Automation          | Automation                                                |
| Windows capture     | Capture, Network                                          |
| Router              | Router, RouterLists, RouterFirewall, Blockcheck           |
| Logs and debugging  | Logging, Process, Engine                                  |
| Everything          | all groups                                                |

**Tests:** the screen to group mapping, the level filter, the visibility rules of 2, 6 and 7 as a pure function `row_state(def, cfg, target, level)` with a case table; the rest is manual.

**Do not:** write settings rows, add a showcase page, hide a configured setting.

---

### Slice 9: process, logging and engine options (parts B.1)

**Files:** `src/catalog/global.rs`, `src/ui/page_settings.rs`.

**What it does:** adds every row of Appendix B.1 to the catalog and to the screens Logs and debugging and Everything, and wires them into the compiler and the preview. Examples a user will use: the debug log target, whether the engine is allowed to intercept, conntrack timeouts, the IP cache, reassembly, the server mode, the Lua startup file and blobs.

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.1.
2. The debug log setting offers four choices in words (off, console, to a file, system log) and one path field for the file choice; the file choice requires a path.
3. `ctrack_timeouts` is edited as four numbers with their meaning (connection start, established, closing, and optionally UDP), in seconds.
4. The `--lua-init` and `--blob` lists are edited with `ListEditor` and `PathPicker`; a `--lua-init` value is accepted only as `@path` (Appendix C), a blob with the grammar of section 8.
5. Every setting in B.1 shows in the preview with the exact line the compiler writes.
6. A setting with risk `Dangerous` has an extra confirmation line before it can be set (a checkbox with the risk written out), and the compiler writes it only when the checkbox state is stored with the setting.
7. The settings that exist only for the router do not appear when the target is Windows.

**Tests:** `catalog_b1`, `kinds_b1`, `compile_b1` golden scenario, `confirm_dangerous`.

**Do not:** Linux-only service options that the router scripts set themselves (Appendix C).

---

### Slice 10: profiles, filters and ranges (parts B.2, B.3)

**Files:** `src/catalog/profile.rs`, `src/ui/page_settings.rs`.

**What it does:** adds the rows of B.2 and B.3 and the Traffic screen: a list of profiles with add, duplicate, rename, reorder, skip, template and import, and for each profile its filters, its ranges and its ordered steps (steps are filled by slice 13).

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.2 and B.3.
2. The profile list shows the order that the engine uses ("the first profile that matches is used") and moving a profile up or down changes the compiled order.
3. A profile name follows section 4.2; a duplicate name is rejected with `DuplicateName`.
4. Template and import: a profile imports templates by name; the importing profile shows which settings come from which template; deleting a used template is refused with a message naming the users.
5. Port filters use `PortEditor` with the words "all except" for `~` and "any" for `*`.
6. Protocol filter (`filter_l7`) offers the flow protocols of the manual's table as words with their payload names in the details.
7. The payload filter offers the payload types of the manual's table, plus `all` and `known`, and accepts the `~` inversion only where the manual allows it for the function argument (B.7), not for the profile filter.
8. Counter ranges use `CounterEditor` and show an example ("outgoing: first 10 data packets").
9. The default `--out-range=a` and `--in-range=x` are shown as defaults and are written only when changed.
10. The explanation of the jump rule of the manual (a profile can change once the protocol and the host name become known) appears as help text on the Traffic screen.

**Tests:** `catalog_b2_b3`, `profile_order`, `template_import`, `counter_editor`, `payload_inversion`.

**Do not:** the steps' functions (slice 13), the capture filters of Windows (slice 11).

---

### Slice 11: Windows capture and network filters (parts B.4, B.5)

**Files:** `src/catalog/capture.rs`, `src/ui/page_settings.rs`.

**What it does:** adds the rows of B.4 and B.5 and the Windows capture screen: which packets the driver hands to the engine, and when the engine is active (by Wi-Fi name or by network).

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.4 and B.5.
2. The screen starts with a short picture-and-words explanation of what capture is and why capturing less saves processor time.
3. The capture builder rows (ports in and out per protocol) use `PortEditor`; the raw filter rows use `Raw` with a link to the WinDivert filter language page in the details.
4. `wf_raw` set together with any builder row gives `Conflict`; `wf_tcp_empty` shows the manual's warning that it costs processor time and what it changes (the packet counter).
5. `wf_save` and the raw filter file paths show the exists indicator.
6. The `nlm_list` action lists the connected networks by running the engine (`--nlm-list`) in the background and shows the names with their identifiers so the person can pick one; the list is never stored.
7. The Wi-Fi filter shows the manual's note that it needs the wireless feature on Windows Server.
8. The compiler writes the rows in Appendix B.4 order and nothing else.
9. `--wf-iface` is shown with the explanation "number of the network adapter" and a button that lists adapters when the engine can (otherwise a plain number field).
10. The raw part picker lists the example filter files found in `init.d\windivert.filter.examples` of the install folder with a plain title each (first QUIC packets, Discord voice, STUN, WireGuard, DHT); a file that is not there is not offered.
11. Rows whose kind is `action` (`nlm_list`, `dry_run`) are shown as buttons, are never stored in the configuration and never written by the compiler.

**Tests:** `catalog_b4_b5`, `capture_conflicts`, `compile_b4` golden scenario, `nlm_parse` on a fixed output.

**Do not:** start the engine with interception, add router rows.

---

### Slice 12: lists, automatic lists, cache, server mode (part B.6)

**Files:** `src/catalog/lists.rs`, `src/ui/page_settings.rs`.

**What it does:** adds the rows of B.6 and the Domains and lists screen: domain and address inclusion and exclusion lists (file or typed in), the automatic list and its detector settings, the IP cache, the server mode.

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.6.
2. Typed lists use `ListEditor` with the cleaning of `domains.rs` (duplicates removed, limit applied, invalid items reported by count and shown).
3. The prefixes of the manual are available as checkboxes on a list item, not as characters to remember: "also match subdomains" is on by default (no prefix), off adds `^`; "exception inside this list" adds `!`.
4. The automatic list shows its eight detector settings in plain words with their defaults (3 failures, 60 seconds, 3 retransmissions, 32768, 4096, 4 and 1 packets) and one picture-style sentence of what counts as failure and what counts as success.
5. An automatic list on a template and the same on an importing profile gives `Conflict` (section 8).
6. The screen explains the manual's rule that a profile with an automatic list is selected whenever a host name is known, and that a profile with ordinary lists is selected only when the name matches.
7. Importing a list from a file or an address uses the existing import with the same cleaning; the address import runs in the background.
8. `ipcache_hostname` carries the manual's warning (several domains can share one address) in its details and is off by default.
9. The server mode setting explains in words that it swaps what "outgoing" and "incoming" mean and is shown with `Careful`.

**Tests:** `catalog_b6`, `list_prefixes`, `auto_list_conflict`, `domain_clean` reuse.

**Do not:** download lists from the internet by itself, resolve domains to addresses.

---

### Slice 13: methods (parts B.7, B.8, B.9)

**Files:** `src/catalog/methods.rs`, `src/ui/page_settings.rs`.

**What it does:** adds the rows of B.7, B.8, B.9 and the Methods screen. A method (a desync function) is added to a profile as a step. Each function is explained by one sentence and a small diagram in words ("real packet is cut in two pieces, sent in reverse order"). Its arguments appear as `SettingRow`s with the shared sets (fooling, packet id, fragmentation, rebuilding, sending) shown as collapsible groups that are shared by every function that uses them.

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.7, B.8 and B.9.
2. The function picker is a list of plain titles; the function's id and name appear only with `show_flags`.
3. A function lists only the standard sets that it accepts (the manual lists them per function) and shows the default payload filter and direction of the function.
4. The marker editor shows a sample request (a TLS client hello and an HTTP request drawn as bytes with the host name highlighted) and marks where each marker falls; a marker that cannot resolve for that payload type is flagged.
5. Steps can be added, removed, duplicated and moved; the step list shows the order and the manual's note that the order is the order of execution.
6. `seqovl` and `pos` follow the per-function rules (one marker, a marker list, a number only), checked by the grammar with a test per function.
7. Functions the manual marks as "lasting" or incompatible (`oob` with the split functions, `syndata` and `wssize` that work before a host name is known) show the manual's warning in the details and, for `oob`, a `Conflict` relation with the split functions in the same profile.
8. `tls_mod` offers the five modifications as check boxes with their arguments (`sni` takes a domain).
9. `autottl` fields (`ip_autottl`, `ip6_autottl`) are edited as delta, minimum and maximum numbers with the example from the manual.
10. A function argument that takes a blob offers the standard blobs by name (fake default TLS, fake default HTTP, fake default QUIC) and the user's own blobs of the configuration.
11. The compiler writes the arguments in the order given by the user and escapes as in slice 7.
12. `luaexec` and the other developer functions of Appendix C are not offered anywhere, and an imported step that uses one is kept as a raw line with a warning.

**Tests:** `catalog_b7_b8_b9`, `function_args`, `marker_sample`, `step_order`, `tls_mod_args`, `oob_conflict`.

**Do not:** the orchestrator functions (slice 14), arbitrary Lua text (Appendix C).

---

### Slice 14: automation (parts B.10, B.11)

**Files:** `src/catalog/automation.rs`, `src/ui/page_settings.rs`.

**What it does:** adds the rows of B.10 and B.11 and the Automation screen: the program can switch strategy by itself when a site stops opening (`circular`), repeat steps (`repeater`), run steps only under a condition (`condition`, `per_instance_condition`, `stopif`).

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.10 and B.11.
2. A "strategies in rotation" editor groups the steps of a profile into numbered strategies; the compiler writes the `strategy=N` argument on each step and the numbering is continuous from 1 (a gap is impossible in the editor and rejected by `validate_config`).
3. Marking one strategy as final writes `final` on one step of it and the editor allows only one final strategy.
4. The rotation shows the detector settings (B.11) in plain words with the defaults and the manual's advice that the detector needs both incoming and outgoing traffic to be captured, and warns when the profile's ranges or the capture settings make that impossible (`in_range=x` and no incoming capture).
5. `repeater` shows the call pattern of the manual (`1-2-3-1-2-3`) as a drawn example for the chosen numbers and allows nesting.
6. The condition functions are offered by title (always, never, random with a percentage, payload contains text, timestamps present) and `cond_lua` is not offered (Appendix C).
7. `stopif` is allowed only inside a rotation, with a message otherwise.

**Tests:** `catalog_b10_b11`, `rotation_numbering`, `final_strategy`, `detector_warnings`, `repeater_example`.

**Do not:** Lua text, new orchestrators.

---

### Slice 15: router and blockcheck2 (parts B.12, B.13)

**Files:** `src/catalog/router.rs`, `src/model/compile_router.rs`, `src/ui/page_router.rs`, `src/ui/page_settings.rs`.

**What it does:** adds the rows of B.12 and B.13 and the Router screen: the variables of the OpenWrt `config` file, the generated `NFQWS2_OPT` from the same profiles and steps as on Windows, and the variables of the router-side `blockcheck2`. Output is text for the person to copy or to run over SSH by key; the program never stores router credentials.

**Acceptance criteria:**

1. `catalog_matches_spec` and `fixture_covered` for B.12 and B.13.
2. `compile_router` writes each set variable as `NAME="value"` lines appended to a copy of `config.default`, writes `NFQWS2_OPT` as the profiles of the configuration with `--new` between them on separate lines, and never writes the options the startup scripts add themselves (Appendix C list).
3. The list placeholders `<HOSTLIST>` and `<HOSTLIST_NOAUTO>` are offered as "use the standard lists" in profile filters on the router target and written as the manual says, together with `MODE_FILTER=hostlist`; the user's typed list goes into the standard user list file `ipset/zapret-hosts-user.txt`. A direct `--hostlist=<path>` to a file inside `/opt/zapret2` is refused with the manual's reason. Own list files of extra profiles are written outside it, to `/etc/zapret2-easy/`, and named with `--hostlist=` there.
4. Router output for the same profiles shows the same settings as Windows except those that exist for one target only; the comparison table of `describe` marks the difference in words.
5. `OPENWRT_LAN` and `OPENWRT_WAN4/6` accept router interface names (`lan`, `wan`), and a name such as `br-lan` is rejected with the manual's explanation (the Linux device name is not the router interface name).
6. The `MODE_FILTER` choice explains the four modes in words; `autohostlist` requires the automatic list in the profile.
7. The blockcheck2 variables are written as an environment prefix for a shell line (`NAME=value` pairs, value validated by section 8, no spaces) and the line is offered to copy or to run over SSH in batch mode. `SCANLEVEL` is one of `quick`, `standard`, `force`; the sweep depth "very quick" is sent as `quick`.
8. Every command or file generated for the router is written with a quoted here-document or as separate quoted arguments; a test feeds shell metacharacters (`$(x)`, backticks, `;`, `&`, newline) into every value kind and finds them either rejected by validation or inert in the output.
9. Existing router actions of v0.3.0 (download, test connection, run non-interactive steps over SSH, open a terminal) keep working. (manual)

**Tests:** `catalog_b12_b13`, `compile_router` golden scenarios, `shell_injection`, `interface_names`, `mode_filter`.

**Do not:** local Linux mode, storing SSH keys or passwords, running the interactive installer in the background.

---

### Slice 16: presets, preview, import and "what does it do"

**Files:** `src/model/presets.rs`, `src/model/describe.rs`, `src/ui/page_preview.rs`, `src/ui/page_settings.rs`.

**What it does:** the Quick setup screen with named presets (Appendix D), the Preview page with the generated file, validation, plain-language description, import of an existing `winws2` file, and the buttons that save the configuration and run a validation or trial.

**Acceptance criteria:**

1. Each preset of Appendix D applies to a configuration without errors, shows what it will change before applying, and can be undone once by "Undo".
2. A preset never removes a profile it did not create; it adds its own with the name given in Appendix D.
3. `describe` returns, for each profile, a sentence that names what traffic it covers and what it does, built only from catalog `plain` texts and values, in both languages; it has no option names.
4. The Preview page shows the compiled lines with a copy button, a list of issues with a button that jumps to the setting, and the plain-language description side by side.
5. "Validate" runs `winws2.exe --dry-run @<file>` through the runner and shows its output; it is disabled when the engine is missing, with the reason.
6. "Save" writes the configuration and list files into the install folder through `storage` with the backup of the previous `guide.conf` as `guide.conf.bak`.
7. "Trial run" and "Stop" keep the behaviour of v0.3.0 and offer `--debug=1` as a check box.
8. Import: the page accepts a file path or pasted text, shows the issues, shows which lines became settings and which were kept as raw lines, and applies only after confirmation.
9. A saved configuration that came from a sweep plan (slice 2) opens in this page and compiles unchanged.
10. Opening a configuration written by v0.3.0 shows it as the equivalent profiles without loss. (manual)
11. Import marks every option that makes the engine read a file (`--lua-init`, `--blob` with a file, `--wf-raw-part`, a raw filter file, `--debug` with a file, list files) and shows a danger notice for each one whose path is outside the install folder; those options are applied only after a separate check box "I trust this file" is set for each of them, because a Lua file runs with the rights of the service.

**Tests:** `presets` (apply, undo, naming), `describe` (both languages, no flags), `preview_state` (button enablement), `import_report`, `save_backup`.

**Do not:** presets that disable security-relevant options, automatic apply at start, anything that sends a configuration to a server.

---

### Slice E: operational readiness

Slice E makes the product fit for permanent use. The numbers come from the table of section 1.

**What to build:** configuration check at start, a log file, version display, handling of failures of the settings file, handling of a missing or damaged zapret2 installation, limits and performance measures.

**Acceptance criteria:**

1. At start the program checks `ZAPRET2_EASY_HOME`, the install folder and the settings file; an unusable value prints a clear message and falls back to the default directory when possible; a directory that cannot be written ends with a window that says so and exits with a non-zero code. No half-started program.
2. The log is a structured text file in the settings directory (level, time in UTC, event), rotated at 5 MB with 3 files kept. Start, stop and errors are written. No setting values, domain names typed by the person, paths of the user profile or secrets are written: a test feeds sentinel strings through the whole configuration and the diagnostics and finds none in the log.
3. A damaged `settings.json` (not valid JSON, wrong types) is not overwritten: the program copies it to `settings.json.broken`, tells the person, starts with defaults, and offers to import from the backup.
4. A missing disk space or a locked file on save shows a message with the reason and keeps the previous file (injected failure).
5. A missing or damaged install (no `winws2.exe`, hash differs from `.version` record) is shown on the Overview page with one button that repairs it by running the download again.
6. Performance: a configuration with 20 profiles, 200 steps and 5000 domains compiles and validates within the budget of section 1; the settings screen with the full catalog redraws within 16 ms on the reference machine (CI: load).
7. Memory under the budget of section 1 with the largest configuration. (CI: load)
8. The program and schema versions appear in the window footer, in `--version`, in the log at start and in diagnostics.
9. A long task cannot start while another runs; closing the window during a task asks, with a button that names the action, whether to stop the task.
10. Stopping a sweep or a trial run leaves no `winws2.exe` process behind (test with a fake process runner, and manual on Windows).

**Tests:** `config_check`, `logging`, `broken_settings`, `save_failure`, `repair_state`, `load`, `task_lock`.

**Do not:** a scheduler for backups inside the program, encryption of the settings file, cloud backup, metrics beyond the log.

---

### Slice D: documentation in the source language

The slice does not change product code.

**Files:** README, CONTRIBUTING, SECURITY, CHANGELOG, LICENSE, issue and pull request templates (English only).

**What it does:**

- README: description, what the program does, quick start, a table of every environment variable and flag, a "Security" section (threat model in simple words, administrator rights, what is downloaded and verified), backup and restore, update, development, tests, contributing, the list of the settings screens with a pointer to Appendix B of `tech.md`.
- CONTRIBUTING: how to run `gate`, the commit format, how to add a catalog row, how to add a dictionary pair, how to add a test. SECURITY: how to report a vulnerability, supported versions. CHANGELOG: Keep a Changelog format, SemVer versions, each settings schema migration marked with advice to keep a copy.

**Acceptance criteria:**

1. The documents exist and contain the sections above.
2. Every environment variable and flag the code reads is in the README and the other way round; a test compares the lists.
3. The quick start works on a clean Windows machine. (manual)
4. Links in documents work. (CI: links)
5. SECURITY names a private reporting channel and the supported versions. The README says that the program needs administrator rights and why.
6. README lists every group of Appendix B with its number of settings; a test compares the numbers with the catalog.

**Do not:** translations (slice L), a documentation site, videos.

---

### Slice L: localization

The slice enables the document languages. The product already shows Russian and English.

**What to build:**

- Translations of `tech.md` and of the documents of slice D into Russian; the owner switches the header line to `Localization: enabled` and raises the version.
- Proofreading of the Russian and English texts of the catalog by the owner or a native speaker: titles, plain sentences, glossary, error texts.
- Fonts that cover Cyrillic and, if added later, CJK; layout fixes for the longest strings.

**Acceptance criteria:**

1. Dictionaries of all languages have the same key sets and the same placeholders; values are non-empty; the same holds for every `Text` of the catalog.
2. Dates and numbers shown to the person use the language's conventions; the document language is set where the output format has a place for it.
3. The settings screens, the Preview page and every error text are readable in both languages at 900 pixels and at 200% scale without cut-off text. (manual)
4. The main scenario (install, sweep, apply plan, save, start service) passes in each language. (manual)
5. `docs` in mode `enabled` is green for `tech.md`, README, CONTRIBUTING, SECURITY, CHANGELOG and their translations. (CI: gate)
6. Translations are proofread by a native speaker or the owner. (manual)
7. `tech.md` says `Localization: enabled`, version raised. (CI: gate)
8. Every plain sentence of the catalog has been read by a person who is not a developer and understood without help. (manual)

**Do not:** translate user data, add dialects beyond the list, load dictionaries over the network.

---

### Slice R: release and acceptance

The slice does not change product code except the version number.

**What to build:** the release pipeline of section 20, the release candidate and the acceptance run.

**Acceptance criteria:**

1. All slices are closed and the main branch is green on `gate-full`, `audit`, `secrets`, `mut`, `dryrun`. (CI: gate)
2. The global completeness test passes: every line of `tests/fixtures/manual-options.txt` is in the catalog or in Appendix C, and every row of Appendix B is in the catalog.
3. A release by tag creates the `.exe`, `SHA256SUMS`, and release notes from the CHANGELOG. (CI: release)
4. The version in the manifest, the top CHANGELOG entry and the tag are the same, otherwise the release fails. (CI: release)
5. The `.exe` asks for administrator rights at start (manifest). (CI: release)
6. Update from the previous release and from v0.2.0 settings is checked on a copy of real data. (manual)
7. The release candidate ran for the trial period of section 1 on a real machine and on a real router with no blocking defects. (manual)
8. The security review of the table in section 18 is done, `audit` and `secrets` are clean. (manual)
9. Branch protection and private vulnerability reporting are on. (manual)
10. An installation followed from the README on a clean machine works, and removal leaves the machine as before (service, driver, folder). (manual)

**Do not:** new features, public listing in third-party stores, automatic updates without the person.

---

## 16. Review after every slice

A separate session in a fresh context: the reviewer reads `tech.md`, the diff of the slice and the result of `gate-full`, not the reasoning of the author. The slice is ready, the gate is green. The task is to look for problems, not to praise.

Checklist:

1. Reading and writing of the settings file only in `model/storage.rs`. Pages and catalog files do no file input or output.
2. Field and setting names match sections 4 and Appendix B, no variants (`ipv_6` for `ipv6`, `filter_tcp_ports` for `filter_tcp`).
3. No process is started outside `runner.rs`, `sweep.rs`, `tray.rs`; no command line is built from user text by joining strings.
4. No handling of errors that cannot happen. Real operating failures are handled where slice E handles them.
5. Tests check the criteria, not the implementation. Every criterion with a rejection has a test of the rejection. One condition broken in the implementation turns at least one test red. Assertions compare with an expected value, not "something exists".
6. Section 6 primitives are used, no hand-made replacements.
7. No dead code: unused exports, widgets, dictionary keys, catalog rows that Appendix B does not list. No stubs, `TODO`, `FIXME`, commented-out code.
8. No files, abstractions or dependencies beyond sections 2 and 3.
9. Security (section 18): no user text inside a script without quoting; every imported value passes section 8; path-bearing options are flagged; no secrets or user data in log, diagnostics and error messages.
10. Language (section 17): no visible string outside `Text` and `t!`; both languages present; no option names in plain-language sentences.
11. Plain language: every new `plain` sentence is one sentence, up to 25 words, says what the person will notice, names the risk when there is one, and uses no abbreviation that has no glossary entry.
12. Accessibility (section 19): labels mean something, focus order follows reading order, state is never carried by color alone, loading, empty, error and success states exist where possible.
13. `criteria` names no criterion without a test, coverage and mutation did not drop.
14. Coverage exceptions are justified by a comment.

Format of a finding: `blocker|follow-up`, `file:line`, what is broken, why.

- `blocker` is fixed in the same session, then the gate runs again; the slice is not closed until CI is green.
- `follow-up` is a problem outside the slice. The reviewer lists it in the report; the author does not fix it. The owner decides about it. This keeps the surgical edits of section 14.
- A bug found gets a regression test `BUG-<n>` (section 9).

---

## 17. Multilingual

Languages from the parameter table: Russian (default) and English. Translation of documents is made in slice L, before release. The mode is recorded in the header of `tech.md` as `Localization: deferred` or `Localization: enabled`.

Product, from the first slice:

- Every string the person sees is a `Text { ru, en }` in `catalog/` or an argument pair of `t!(state, "ru", "en")` in `ui/` and `cmds.rs`. There are no other literals with visible text in code.
- Placeholders are `{name}`. The key of a validation error is `error.<code>` (section 8); its two texts live in `catalog/texts.rs` as a `Text` per code. A test checks that every `ErrorCode` has one.
- The translation function takes the language as a parameter. The state passes it down; there is no global "current language".
- Dates and numbers use the conventions of the language: a number formatter in `i18n.rs` (decimal comma in Russian, dot in English), dates in the form `2026-11-23` with 24-hour time in both.
- User data is not translated: domain names, paths, profile names.
- Scripts that run on the machine write their messages through the phrase table of `i18n.rs`; a test over every script checks that the English version has no Russian letters (slice 1, criterion 9).
- The document language is set where the output format has a place for it.

Product, in slice L:

- The language is chosen in the application settings, default from the system language on first start (Russian when the system language is Russian, otherwise English).
- Fonts that cover Cyrillic are checked on the longest string of each screen.
- There are no counters in the interface that need plural forms. A counter that appears is a `CONTRACT GAP`; the answer is the plural rules of a locale library.

Documents:

- List: `tech.md`, README, CONTRIBUTING, SECURITY, CHANGELOG. Exceptions: `LICENSE` (English original) and templates in `.github/` (English only).
- A file without a suffix is the source. For `tech.md` the source is in the language of the parameter table, for the others English. Translations live next to it: `NAME.<language>.md`.
- The first line of a translation: `<!-- i18n-source: NAME.md sha256:<12 hex> -->`. The hash is the first 12 characters of the SHA-256 of the source with `\r\n` replaced by `\n`. When the source changes, the translation is updated and the hash recomputed, otherwise `docs` is red.
- `docs` in mode `enabled` compares structure: levels and order of headings, number of code blocks, and for `tech.md` the version line. Code blocks, commands, file names and variable names are not translated. In mode `deferred` only placeholders and the presence of sources are checked.
- The session executor translates in slice L. Before release a native speaker or the owner proofreads the translations.
- Translations of `tech.md` are for people; the executor reads only `tech.md`.

---

## 18. Security

Threat model. We protect: the person's internet connection (a wrong configuration can cut it), the integrity of the files installed and run with administrator rights (the engine, its driver, Lua scripts, the program itself), the settings and generated configuration on the machine, and the router that the person administers. Attackers: a network attacker or a damaged mirror that alters a download; a malicious configuration file, list or address that the person imports; a malicious text inside values (shell and PowerShell metacharacters, control characters); another local program that edits the settings file. Out of the model: malware already running with administrator rights, physical access, a compromised upstream release of `bol-van/zapret2` or of this repository (the checksum file comes from the same release, so it detects damage and partial tampering but not a malicious release), the provider's own filtering, what the person chooses to unblock.

Measures. Column "where checked" holds criterion ids.

| threat                                                    | measure                                                                                                                       | where checked      |
| --------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| Tampered or damaged download of zapret2                   | HTTPS only, every listed file is compared with `sha256sum.txt` before anything is installed, nothing is run before that       | S1.3, S1.4         |
| Tampered self-update                                      | HTTPS only, size check, SHA-256 from `SHA256SUMS` of the same release, the file is deleted when it differs                    | S5.4, S5.5, S5.6   |
| Command injection into PowerShell                         | scripts run through `-File`; every inserted path or text goes through the single quoting function; domains are normalised to `[a-z0-9.-]`; the install folder has no spaces and no quotes | S1.10, S2.2, S0A.11 |
| Command injection on the router (shell)                   | values validated by section 8 (no spaces, no control characters); output uses a quoted here-document or separate quoted arguments; SSH runs in batch mode through the system client | S15.8              |
| A malicious imported configuration runs code              | import never executes anything; lines the program does not know are kept as raw lines and shown; options that read files are flagged and need a separate confirmation; Lua text options are not supported | S16.8, S16.11, S7.6 |
| Arbitrary Lua text (`--lua-init` text, `luaexec`, `cond_lua`) | not part of the catalog (Appendix C); only files named with `@path` are accepted                                          | S9.4, S13.12, S14.6 |
| Wrong configuration cuts the connection                   | a configuration is validated before it is saved, `--dry-run` runs before the service is installed, the trial run has a stop button, `Dangerous` settings need a confirmation | S7.9, S9.6, S16.5  |
| Another local program edits the settings file             | the file is validated at load; a damaged file is copied aside and defaults are used; unknown fields are ignored, wrong types rejected | S0A.4, SE.3        |
| Leak of data through log and diagnostics                  | no secrets are stored at all; log and report hold no typed domains, user paths or tokens; sentinel tests                       | S4.5, SE.2         |
| Resource exhaustion                                       | limits of section 8, at most 32 simultaneous site tests, timeouts on every request, one background task at a time              | S2.7, SE.9         |
| Privilege misuse                                          | administrator rights only for the service and driver actions; the manifest asks at start; no silent elevation; UAC prompts are the system's | S0B.1, SR.5        |
| SSH credentials                                           | the program stores no passwords or keys; it uses the system `ssh` with keys; the first host key is accepted automatically (`accept-new`) and this is stated in the README | S15.9, SD.5        |
| Vulnerable dependencies                                   | `audit` in CI and on a schedule, automatic dependency updates                                                                 | CI                 |
| Secrets in the repository                                 | `secrets` in CI, tokens never committed                                                                                       | CI                 |
| Compromised CI pipeline                                   | actions pinned by commit SHA, token rights read-only except in the release job, no untrusted code runs with secrets           | review, SR.8       |

Storage and files:

- The settings directory is under the user's profile. The program does not widen its permissions.
- Files are written next to the target and renamed, so a crash leaves a whole file.
- Paths that come from the person are used as given, never expanded through a shell, and never opened as a command.

Authentication. None: the program is a local desktop tool and has no accounts. Access is the access of the Windows user. The README says this.

Lint rules (clippy and the scan test of slice 0A):

- `#![forbid(unsafe_code)]` in the crate;
- `clippy::todo`, `clippy::unimplemented`, `clippy::dbg_macro`, `clippy::unwrap_used` and `clippy::expect_used` outside tests and the startup code;
- `Command::new` only in `runner.rs`, `sweep.rs`, `tray.rs`; the program names `cmd`, `sh` and the arguments `/C`, `-c`, `-Command` do not appear in the scan except in the allowed terminal opener of `runner.rs`;
- no `#[ignore]` and no skipped tests;
- no `TODO`, `FIXME` and no "not implemented" stubs.

---

## 19. Accessibility and usability

Goal: a person who has never read the zapret2 manual can use every screen, with a mouse or a keyboard, in either theme, in either language.

Layout and reading:

- A screen has a title of the page and a sentence under it that says what the screen is for.
- Rows follow section 6. A setting is never explained only by its option name.
- Order of focus follows the reading order: navigation, search, level switch, rows from top to bottom, action buttons.
- A visible focus indicator on every interactive element.
- Text contrast 4.5 to 1 and control contrast 3 to 1 in both themes (criterion S0A.12). Information is never carried by color alone: risk, level, platform, success and failure always have a word.
- A hit area of at least 24 by 24 points. Text is never smaller than 12 points.
- A scale up to 200% and a window width of 900 pixels without cut-off content (manual, S8.9, SL.3).
- Long lists scroll inside their own area; the page does not scroll sideways.

States: every list and every action has a loading state (progress and the name of the task), an empty state with a sentence that says what to do next, an error state with the error text of section 8 or the text of the failure, and a success state.

Keyboard: the main scenario (install, sweep, apply plan, save, start the service) is done with Tab, Shift+Tab, Enter and Space only (manual).

Screen readers: the toolkit's screen-reader bridge (AccessKit) is not enabled in v1. This is a stated limitation in the README and a candidate for a later version through `CONTRACT GAP`.

Plain language (see section 6): the explanations are the main accessibility feature of this product. A review reads each new sentence as a person who does not know what DPI is.

Command line: `--version` and `--help` only, plain text on stdout, errors on stderr, a non-zero exit code on any error, no color.

---

## 20. CI/CD and release

CI is the mandatory barrier: a slice is closed when CI is green on the branch of the slice.

CI pipeline: triggers `push` to the main branch, `pull_request`, a weekly schedule. The token has read rights only. Obsolete runs are cancelled. The toolchain version comes from `rust-toolchain.toml`, dependencies come from `Cargo.lock` (`--locked`), the cache is on. Actions are pinned by the full commit SHA with the version in a comment; the dependency bot sends updates. The runner is `windows-latest`, because the product is a Windows program.

| job        | what it runs                                                    | why                                                                                    |
| ---------- | --------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `gate`     | `gate`                                                          | format, lint, types, documents, traceability, tests, coverage                          |
| `e2e`      | `build`, then `e2e`                                             | the built binary; a report is saved on failure                                         |
| `scripts`  | parse every generated PowerShell script with the PowerShell parser | syntax errors in scripts that tests on other systems cannot run                    |
| `dryrun`   | download the pinned zapret2 release, verify its `sha256sum.txt`, run `winws2.exe --dry-run @file` on every golden file with absolute paths | the generated configuration is accepted by the real engine |
| `audit`    | `audit`                                                         | vulnerable dependencies, also on schedule                                              |
| `secrets`  | `secrets`                                                       | secrets in history                                                                     |
| `mutation` | `mut` on pull requests                                          | weak tests of the pure modules                                                         |
| `load`     | load and resource tests of slice E                              | the performance budget and the memory budget                                           |
| `links`    | check links of the documents                                    | broken links                                                                           |

Protection of the main branch (once, by hand): required checks `gate`, `e2e`, `scripts`, `dryrun`, `audit`, `secrets`, `mutation`; merge through a pull request even for one developer; force push forbidden.

Release by tag `v*.*.*`:

1. `gate` and `e2e`.
2. Check: the version in `Cargo.toml`, the top entry of CHANGELOG and the tag are the same.
3. `build` with the default features (the tray included). If the tray feature does not compile, the release fails; a build without it is allowed only for pull request previews.
4. Embed the administrator manifest with `mt.exe`; the step fails the release when it fails.
5. Write `SHA256SUMS` for the `.exe`.
6. Publish the release with the `.exe`, `SHA256SUMS` and the notes from CHANGELOG.

Only the release job has write rights (contents).

Delivery: there is no automatic deployment, the owner publishes releases. Rules: configuration through the settings file and the environment variable of section 2, no secrets in the program, migrations only forward and with a backup before them, rollback is the previous release plus the `.bak` of the settings.

Versioning by SemVer. A new settings schema migration goes into CHANGELOG, and the README advises making a copy of the settings before updating.

---

## Appendix A. Stack profile

This project uses profile A.3 (Rust). The command table is in section 2. Details:

- The toolchain version is in `rust-toolchain.toml` and in `rust-version` of the manifest; CI checks that both are the same.
- Property tests with `proptest`; fuzzing with `cargo fuzz` for `model/grammar.rs`, `model/import.rs` and `domains.rs` (a fuzz target per module, run on a schedule, a crash becomes a `BUG-<n>` test).
- `#![forbid(unsafe_code)]` at the crate root.
- Clippy lints of section 18 are set in `Cargo.toml` under `[lints.clippy]`.
- The vocabulary is `Text` and `t!` pairs; the compiler requires both fields, the tests check placeholders and non-empty values.
- Coverage thresholds of 100% for the pure modules are a separate `cargo llvm-cov` run limited to their paths.
- The `.exe` is built with `cargo build --release --locked` and gets its administrator manifest in the release job.
- The scan test of slice 0A reads the source files as text; it needs no extra tool.

---

## Appendix B. Settings catalog

This appendix is part of the contract. A test (`catalog_matches_spec`, section 15) reads it and compares it with the catalog in the code. Do not change its table format.

### B.0 How to read the tables

Every row of a part table has these nine columns, in this order:

`id | option | kind | default | level | risk | on | title | plain`

- `id`: the catalog id (section 4.1).
- `option`: the option name of the zapret2 manual, or the router variable in capitals. The word the program writes into the configuration.
- `kind`: one of `flag`, `bool01`, `int MIN..MAX`, `text MAX`, `path`, `choice a/b/c`, `choices a,b,c`, `ports`, `icmp`, `ipproto`, `counter`, `markers`, `marker`, `hex`, `ident`, `domains`, `ips`, `blob`, `timeouts`, `autottl`, `ifindex`, `action`, `raw`. A name starting with `@` inside `choice` or `choices` is a named list from B.0.1 and is replaced by its items. A `path` that accepts several values is stored as a list.
- `default`: the value the engine uses when the setting is absent, or `-` when the manual gives none. The program writes a setting only when the person sets it.
- `level`: `Basic`, `Advanced` or `Expert`. Basic settings are what an average person might change; Expert settings need knowledge of how the engine works.
- `risk`: `Safe`, `Careful` (can slow things down or break some sites) or `Dangerous` (can cut the internet or run code).
- `on`: `W` Windows, `R` router (OpenWrt), `WR` both.
- `title`: shown to the person, up to 40 characters.
- `plain`: the English source of the explanation, one sentence of up to 25 words. A sentence ends at `.`, `!` or `?` followed by a space or the end of the text.

Relations of a part are lines below its table in the form `` `a` requires `b` `` or `` `a` conflicts with `b` ``. They become `requires` and `conflicts` of the `Def`.

A row whose kind is `action` runs something once and is never written to a configuration.

#### B.0.1 Named lists

- `@payload_types` = `http_req,http_reply,tls_client_hello,tls_server_hello,xmpp_stream,xmpp_starttls,xmpp_proceed,xmpp_features,mtproto_initial,bt_handshake,quic_initial,wireguard_initiation,wireguard_response,wireguard_cookie,wireguard_keepalive,dht,utp_bt_handshake,discord_ip_discovery,stun,dns_query,dns_response,dtls_client_hello,dtls_server_hello,ipv4,ipv6,icmp,empty,unknown`
- `@flow_protocols` = `http,tls,xmpp,mtproto,bt,quic,wireguard,dht,utp_bt,discord,stun,dns,dtls`
- `@split_payloads` = `tls_client_hello,quic_initial`

#### B.0.2 Plain-language names of the traffic kinds

The screens show these words next to the technical names: `http` plain web pages, `tls` secure websites (HTTPS), `quic` secure websites over the newer fast protocol (HTTP/3), `wireguard` WireGuard VPN, `dht` BitTorrent peer search, `stun` voice and video call set-up, `discord` Discord voice set-up, `dns` name lookups, `dtls` secure datagram traffic (video calls), `mtproto` Telegram, `xmpp` chat protocol, `bt` BitTorrent, `utp_bt` BitTorrent over UDP.

### B.1 Process, logging and engine (`g`, slice 9)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| g.debug | --debug | choice off/console/syslog/file | - | Basic | Safe | WR | Debug log | Writes a detailed log of what the program does, which helps to find out why something does not work. |
| g.debug_file | --debug=@ | path | - | Basic | Safe | WR | Debug log file | The file that receives the detailed log when you choose to save the log to a file. |
| g.dry_run | --dry-run | action | - | Basic | Safe | WR | Check the configuration | Checks the settings and that the files they name exist, without starting anything; it does not check script code. |
| g.intercept | --intercept | bool01 | 1 | Expert | Careful | WR | Allow traffic capture | When switched off the program runs its startup scripts and quits without touching any network traffic. |
| g.ctrack_timeouts | --ctrack-timeouts | timeouts | - | Expert | Careful | WR | Connection memory timeouts | Sets how many seconds a connection is remembered while starting, open and closing, and optionally for UDP. |
| g.ctrack_disable | --ctrack-disable | bool01 | - | Expert | Dangerous | WR | Stop following connections | Many methods need connection tracking, so turning it off can make them stop working. |
| g.payload_disable | --payload-disable | choices @payload_types,all | - | Expert | Careful | WR | Skip recognising some traffic kinds | The program will not recognise the chosen kinds of traffic, so profiles that match on them stop matching. |
| g.server | --server | bool01 | - | Expert | Careful | WR | Server mode | Use it when this computer receives connections instead of making them; it swaps what outgoing and incoming mean. |
| g.ipcache_lifetime | --ipcache-lifetime | int 0..2147483647 | - | Expert | Safe | WR | Address memory lifetime | How many seconds the program remembers facts about an address; 0 means for ever. |
| g.ipcache_hostname | --ipcache-hostname | bool01 | - | Expert | Careful | WR | Remember site names by address | Lets early methods use a site name seen before, but sites that share one address can get mixed up. |
| g.reasm_disable | --reasm-disable | choices @split_payloads,all | - | Expert | Careful | WR | Do not join split first messages | The program stops joining the pieces of a large first message, which saves work but can miss the site name. |
| g.writable | --writable | path | - | Expert | Careful | WR | Folder scripts may write to | Gives scripts one folder where they may create files, so only choose a folder you do not mind them changing. |
| g.lua_init | --lua-init | path | - | Expert | Dangerous | WR | Startup script files | Script files that run when the program starts and have its full power, so add only files you trust. |
| g.blob | --blob | blob | - | Expert | Careful | WR | Named data blocks | Loads a file or bytes under a name so methods can send them as fake packets. |
| g.lua_gc | --lua-gc | int 0..86400 | - | Expert | Safe | WR | Script memory clean-up interval | Seconds between clean-ups of script memory; 0 switches the regular clean-up off. |

Relations:

- `g.debug_file` requires `g.debug`

### B.2 Profile identity and composition (`p`, slice 10)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| p.new | --new | flag | - | Basic | Safe | WR | Add a profile | A profile is a group of settings for one kind of traffic, and the program uses the first profile that matches. |
| p.name | --name | text 40 | - | Basic | Safe | WR | Profile name | A name that helps you recognise the profile and lets other profiles copy from it. |
| p.skip | --skip | flag | - | Basic | Safe | WR | Switch the profile off | The profile stays in the list but is ignored, so you can test without deleting it. |
| p.template | --template | text 40 | - | Advanced | Safe | WR | Use as a template | Marks the profile as a template, a reusable set of settings that other profiles can copy. |
| p.cookie | --cookie | text 64 | - | Expert | Safe | WR | Profile tag for scripts | A short text handed to the profile's methods so your own scripts can tell profiles apart. |
| p.import | --import | text 40 | - | Advanced | Safe | WR | Copy settings from a template | Copies the settings of a template into this profile, and your own settings then apply on top. |

Relations:

- `p.import` requires `p.name`

### B.3 Profile filters and ranges (`p`, `r`, slice 10)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| p.filter_l3 | --filter-l3 | choice ipv4/ipv6 | - | Advanced | Safe | WR | Internet protocol version | Makes the profile apply only to IPv4 connections or only to IPv6 connections. |
| p.filter_tcp | --filter-tcp | ports | - | Basic | Safe | WR | TCP ports | Makes the profile apply to ordinary connections on these ports, and 443 covers secure websites. |
| p.filter_udp | --filter-udp | ports | - | Basic | Safe | WR | UDP ports | Makes the profile apply to connectionless traffic on these ports, and 443 covers the newer web protocol QUIC. |
| p.filter_icmp | --filter-icmp | icmp | - | Expert | Safe | WR | ICMP messages | Makes the profile apply to network control messages, such as ping, of the chosen type and code. |
| p.filter_ipp | --filter-ipp | ipproto | - | Expert | Safe | WR | Other IP protocols | Makes the profile apply to rare protocols given by number, because TCP, UDP and ICMP have their own settings. |
| p.filter_l7 | --filter-l7 | choices @flow_protocols,all,known | - | Basic | Safe | WR | Kind of traffic | Makes the profile apply only to traffic the program recognises as one of the chosen kinds. |
| p.filter_mark | --filter-mark | text 40 | - | Expert | Safe | R | Packet mark | Makes the profile apply only to packets that other router software has marked with this value. |
| p.filter_ssid | --filter-ssid | text 200 | - | Expert | Safe | R | Wi-Fi network names | Makes the profile apply only on the Wi-Fi networks with these names, separated by commas. |
| p.filter_ssid_neg | --filter-ssid-neg | bool01 | - | Expert | Safe | R | Invert the Wi-Fi filter | The profile applies on every network except the ones named in the Wi-Fi filter. |
| r.payload | --payload | choices @payload_types,all,known | all | Advanced | Safe | WR | Packet kind for the next methods | Makes the methods that follow act only on packets of the chosen kinds, such as the first secure-site message. |
| r.out_range | --out-range | counter | a | Advanced | Safe | WR | Outgoing packet range | Limits the methods that follow to a stretch of the outgoing connection, such as its first ten data packets. |
| r.in_range | --in-range | counter | x | Advanced | Safe | WR | Incoming packet range | Limits the methods that follow to a stretch of the incoming connection, and by default they never see incoming packets. |

Relations:

- `p.filter_ssid_neg` requires `p.filter_ssid`

Notes: a Wi-Fi name with a space cannot be entered in v1 (section 8, `ContainsSpace`). The flow protocol and payload filters of the Traffic screen are shown with the words of B.0.2.

### B.4 Windows capture (`w`, slice 11)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| w.wf_iface | --wf-iface | ifindex | - | Expert | Careful | W | Network adapter | Captures traffic only on the adapter with this number, written as one number or two numbers joined by a dot. |
| w.wf_l3 | --wf-l3 | choice ipv4/ipv6 | - | Advanced | Careful | W | Capture one IP version only | Hands the program only IPv4 packets or only IPv6 packets, which saves work when you need just one. |
| w.wf_tcp_in | --wf-tcp-in | ports | - | Advanced | Careful | W | Capture incoming TCP ports | The driver hands over incoming connection packets from these ports, which methods that watch server replies need. |
| w.wf_tcp_out | --wf-tcp-out | ports | - | Basic | Careful | W | Capture outgoing TCP ports | The driver hands over outgoing connection packets to these ports, and 443 covers secure websites. |
| w.wf_udp_in | --wf-udp-in | ports | - | Advanced | Careful | W | Capture incoming UDP ports | The driver hands over incoming connectionless packets from these ports, such as 53 for name lookups. |
| w.wf_udp_out | --wf-udp-out | ports | - | Advanced | Careful | W | Capture outgoing UDP ports | The driver hands over all outgoing connectionless packets to these ports, which costs processor time on busy ports. |
| w.wf_icmp_in | --wf-icmp-in | icmp | - | Expert | Careful | W | Capture incoming ICMP | The driver hands over incoming network control messages of the chosen type and code. |
| w.wf_icmp_out | --wf-icmp-out | icmp | - | Expert | Careful | W | Capture outgoing ICMP | The driver hands over outgoing network control messages of the chosen type and code. |
| w.wf_ipp_in | --wf-ipp-in | ipproto | - | Expert | Careful | W | Capture incoming rare protocols | The driver hands over incoming packets of rare protocols given by number. |
| w.wf_ipp_out | --wf-ipp-out | ipproto | - | Expert | Careful | W | Capture outgoing rare protocols | The driver hands over outgoing packets of rare protocols given by number. |
| w.wf_tcp_empty | --wf-tcp-empty | bool01 | 0 | Expert | Careful | W | Also capture empty TCP packets | Also hands over empty acknowledgement packets, which can double the processor use during big downloads and is rarely needed. |
| w.wf_raw_part | --wf-raw-part | path | - | Advanced | Careful | W | Extra capture filter file | Adds a WinDivert filter file whose packets are captured in addition to the chosen ports. |
| w.wf_raw_filter | --wf-raw-filter | path | - | Expert | Careful | W | Narrowing filter file | Narrows everything captured with one more WinDivert filter file, for example to a few server addresses. |
| w.wf_filter_lan | --wf-filter-lan | bool01 | 1 | Advanced | Careful | W | Skip local network traffic | Leaves out traffic to addresses inside your own network, and you switch it off only when you need those packets. |
| w.wf_filter_loopback | --wf-filter-loopback | bool01 | 1 | Expert | Careful | W | Skip traffic inside this computer | Leaves out packets that never leave this computer, and you switch it off when a local name-lookup helper is used. |
| w.wf_raw | --wf-raw | path | - | Expert | Dangerous | W | Write the whole capture filter yourself | Replaces the built-in capture rules with your own filter file, and a mistake can capture too much or nothing. |
| w.wf_dup_check | --wf-dup-check | bool01 | 1 | Expert | Safe | W | Refuse a second identical copy | Stops a second copy of the program from starting with the same capture rules. |
| w.wf_priority | --wf-priority | int -30000..30000 | 0 | Expert | Careful | W | Capture order | Sets the order in which several WinDivert programs see the same packets. |
| w.wf_save | --wf-save | path | - | Expert | Safe | W | Save the capture filter to a file | Writes the capture filter that the program built to a file so you can read or change it. |

Relations:

- `w.wf_raw` conflicts with `w.wf_iface`
- `w.wf_raw` conflicts with `w.wf_l3`
- `w.wf_raw` conflicts with `w.wf_tcp_in`
- `w.wf_raw` conflicts with `w.wf_tcp_out`
- `w.wf_raw` conflicts with `w.wf_udp_in`
- `w.wf_raw` conflicts with `w.wf_udp_out`
- `w.wf_raw` conflicts with `w.wf_icmp_in`
- `w.wf_raw` conflicts with `w.wf_icmp_out`
- `w.wf_raw` conflicts with `w.wf_ipp_in`
- `w.wf_raw` conflicts with `w.wf_ipp_out`
- `w.wf_raw` conflicts with `w.wf_raw_part`
- `w.wf_raw` conflicts with `w.wf_raw_filter`

Notes: the manual's option list prints `--wf-tcp-empty` with a port syntax, but the manual's text describes it as an on and off switch with default `0` and `1` to switch on; the catalog follows the text, and the `dryrun` job checks that the engine accepts `--wf-tcp-empty=1`. `--wf-filter-loopback` is mentioned only in the manual's text on the IP cache, not in its option list. The inline filter text form of `--wf-raw-part`, `--wf-raw-filter` and `--wf-raw` is not supported because it has spaces (Appendix C); only filter files are. The constructor always captures incoming TCP packets with SYN+ACK, FIN and RST by itself.

### B.5 Windows network filters (`w`, slice 11)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| w.ssid_filter | --ssid-filter | text 200 | - | Advanced | Safe | W | Work only on these Wi-Fi networks | The program captures traffic only while the computer is connected to one of these Wi-Fi networks. |
| w.ssid_filter_neg | --ssid-filter-neg | bool01 | - | Advanced | Safe | W | Invert the Wi-Fi list | The program works on every network except the Wi-Fi networks in the list. |
| w.nlm_filter | --nlm-filter | text 200 | - | Advanced | Safe | W | Work only on these Windows networks | The program captures traffic only while the computer is connected to one of these networks known to Windows. |
| w.nlm_filter_neg | --nlm-filter-neg | bool01 | - | Advanced | Safe | W | Invert the network list | The program works on every network except the ones in the network list. |
| w.nlm_list | --nlm-list | action | - | Advanced | Safe | W | Show network names | Lists the network names Windows knows so you can copy the exact names, and it changes nothing. |

Relations:

- `w.ssid_filter_neg` requires `w.ssid_filter`
- `w.nlm_filter_neg` requires `w.nlm_filter`

### B.6 Lists, automatic lists, cache (`l`, slice 12)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| l.ipset | --ipset | path | - | Advanced | Safe | WR | Only these addresses (file) | The profile applies only to servers whose addresses are listed in this file, one address or subnet per line. |
| l.ipset_ip | --ipset-ip | ips | - | Advanced | Safe | WR | Only these addresses (typed) | The profile applies only to the addresses and subnets typed here, separated by commas. |
| l.ipset_exclude | --ipset-exclude | path | - | Advanced | Safe | WR | Skip these addresses (file) | The profile ignores servers whose addresses are listed in this file. |
| l.ipset_exclude_ip | --ipset-exclude-ip | ips | - | Advanced | Safe | WR | Skip these addresses (typed) | The profile ignores the addresses and subnets typed here, separated by commas. |
| l.hostlist | --hostlist | path | - | Basic | Safe | WR | Only these sites (file) | The profile applies only to the sites listed in this file, and subdomains are included automatically. |
| l.hostlist_domains | --hostlist-domains | domains | - | Basic | Safe | WR | Only these sites (typed) | The profile applies only to the sites typed here, separated by commas, and subdomains are included automatically. |
| l.hostlist_exclude | --hostlist-exclude | path | - | Basic | Safe | WR | Skip these sites (file) | The profile ignores the sites listed in this file. |
| l.hostlist_exclude_domains | --hostlist-exclude-domains | domains | - | Basic | Safe | WR | Skip these sites (typed) | The profile ignores the sites typed here, separated by commas. |
| l.hostlist_auto | --hostlist-auto | path | - | Advanced | Careful | WR | Learn blocked sites automatically | The program watches for sites that stop loading and adds them to this file, then treats them as listed. |
| l.hostlist_auto_fail_threshold | --hostlist-auto-fail-threshold | int 1..1000 | 3 | Advanced | Safe | WR | Failures before a site is added | How many failures in a row make the program add a site to the automatic list. |
| l.hostlist_auto_fail_time | --hostlist-auto-fail-time | int 1..86400 | 60 | Advanced | Safe | WR | Time window for failures | The longest pause in seconds between failures before the failure count starts again. |
| l.hostlist_auto_retrans_threshold | --hostlist-auto-retrans-threshold | int 1..1000 | 3 | Advanced | Safe | WR | Repeated sends that count as a failure | How many times the same data may be sent again in one connection before it counts as a failure. |
| l.hostlist_auto_retrans_reset | --hostlist-auto-retrans-reset | bool01 | 1 | Advanced | Careful | WR | Cut stalled connections | Closes a stalled connection when a failure is detected, so the page retries at once instead of waiting. |
| l.hostlist_auto_retrans_maxseq | --hostlist-auto-retrans-maxseq | int 1..2147483647 | 32768 | Expert | Safe | WR | Stop watching sends after this point | After this many bytes sent the program stops looking for repeated sends in that connection. |
| l.hostlist_auto_incoming_maxseq | --hostlist-auto-incoming-maxseq | int 1..2147483647 | 4096 | Expert | Safe | WR | Stop watching replies after this point | After this many bytes received the site counts as working and the failure count resets. |
| l.hostlist_auto_udp_out | --hostlist-auto-udp-out | int 1..1000 | 4 | Expert | Safe | WR | UDP failure: packets sent | A UDP connection counts as failed when at least this many packets went out. |
| l.hostlist_auto_udp_in | --hostlist-auto-udp-in | int 0..1000 | 1 | Expert | Safe | WR | UDP failure: packets received | A UDP connection counts as failed when no more than this many packets came back. |
| l.hostlist_auto_debug | --hostlist-auto-debug | path | - | Advanced | Safe | WR | Automatic list log file | The file that receives the log of what the automatic list decided and why. |

Relations:

- `l.hostlist_auto_fail_threshold` requires `l.hostlist_auto`
- `l.hostlist_auto_fail_time` requires `l.hostlist_auto`
- `l.hostlist_auto_retrans_threshold` requires `l.hostlist_auto`
- `l.hostlist_auto_retrans_reset` requires `l.hostlist_auto`
- `l.hostlist_auto_retrans_maxseq` requires `l.hostlist_auto`
- `l.hostlist_auto_incoming_maxseq` requires `l.hostlist_auto`
- `l.hostlist_auto_udp_out` requires `l.hostlist_auto`
- `l.hostlist_auto_udp_in` requires `l.hostlist_auto`
- `l.hostlist_auto_debug` requires `l.hostlist_auto`

Notes: `ipcache_lifetime`, `ipcache_hostname` and `server` of B.1 are shown on the Domains and lists screen as well, because they affect how lists work. The list file rules of the manual apply to every list: one entry per line, `#` starts a comment, subdomains match automatically, `^` before a name turns that off for the entry, `!` makes a local exception, wildcards are not supported, files are reloaded when changed. The detector defaults in this table are the ones of the manual. A profile with an automatic list is chosen whenever a site name is known (section 15, slice 12).

---

### B.7 Standard argument sets (`s`, slice 13)

These sets are shared by many methods (B.8, B.9). Each row shows once in the catalog and is offered under every method that accepts the set; the compiler writes the argument inside that method's `--lua-desync` value. `fooling` changes how a copy of a packet looks so the real server ignores it. The `s.payload` and `s.direction` rows are the `payload` and `dir` arguments.

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| s.direction.dir | dir | choice in/out/any | - | Advanced | Safe | WR | Direction | Chooses whether the method acts on packets going out, coming in, or both. |
| s.payload.payload | payload | choices @payload_types,all,known | - | Advanced | Safe | WR | Packet kinds for this method | Makes this method act only on the chosen kinds of packets, and a leading tilde means all kinds except those. |
| s.fooling.ip_ttl | ip_ttl | int 0..255 | - | Advanced | Careful | WR | Packet lifetime (IPv4) | Gives the copy a short lifetime in hops so it dies before reaching the server. |
| s.fooling.ip6_ttl | ip6_ttl | int 0..255 | - | Advanced | Careful | WR | Packet lifetime (IPv6) | Gives the copy a short lifetime in hops so it dies before reaching the server. |
| s.fooling.ip_autottl | ip_autottl | autottl | - | Advanced | Careful | WR | Automatic lifetime (IPv4) | Works out the lifetime from the real path, as a change, a lowest and a highest value. |
| s.fooling.ip6_autottl | ip6_autottl | autottl | - | Advanced | Careful | WR | Automatic lifetime (IPv6) | Works out the lifetime from the real path, as a change, a lowest and a highest value. |
| s.fooling.ip6_hopbyhop | ip6_hopbyhop | hex | - | Expert | Careful | WR | Add an IPv6 hop-by-hop header | Adds an optional extra header to IPv6 packets, with six zero bytes unless you give your own bytes. |
| s.fooling.ip6_hopbyhop2 | ip6_hopbyhop2 | hex | - | Expert | Careful | WR | Add a second hop-by-hop header | Adds a second optional extra header of the same kind to IPv6 packets. |
| s.fooling.ip6_destopt | ip6_destopt | hex | - | Expert | Careful | WR | Add an IPv6 destination header | Adds an optional extra destination header to IPv6 packets, with six zero bytes unless you give your own bytes. |
| s.fooling.ip6_destopt2 | ip6_destopt2 | hex | - | Expert | Careful | WR | Add a second destination header | Adds a second optional extra destination header to IPv6 packets. |
| s.fooling.ip6_routing | ip6_routing | hex | - | Expert | Careful | WR | Add an IPv6 routing header | Adds an optional routing header to IPv6 packets, with six zero bytes unless you give your own bytes. |
| s.fooling.ip6_ah | ip6_ah | hex | - | Expert | Careful | WR | Add an IPv6 authentication header | Adds an authentication header to IPv6 packets, with random bytes unless you give your own bytes. |
| s.fooling.tcp_seq | tcp_seq | int -2147483648..2147483647 | - | Advanced | Careful | WR | Shift the sequence number | Moves the packet's position number forwards or backwards so the server throws the copy away. |
| s.fooling.tcp_ack | tcp_ack | int -2147483648..2147483647 | - | Advanced | Careful | WR | Shift the acknowledgement number | Moves the packet's reply number forwards or backwards so the server throws the copy away. |
| s.fooling.tcp_ts | tcp_ts | int -2147483648..2147483647 | - | Advanced | Careful | WR | Shift the timestamp | Moves the packet's time stamp, and it works only when the packet already has one. |
| s.fooling.tcp_md5 | tcp_md5 | hex | - | Advanced | Careful | WR | Add a wrong signature | Adds an invalid signature option so the server drops the copy, with random bytes unless you give 16 bytes. |
| s.fooling.tcp_flags_set | tcp_flags_set | choices FIN,SYN,RST,PUSH,ACK,URG,ECE,CWR | - | Expert | Careful | WR | Switch on packet flags | Switches on the chosen control flags of the packet, which makes the copy look odd to the server. |
| s.fooling.tcp_flags_unset | tcp_flags_unset | choices FIN,SYN,RST,PUSH,ACK,URG,ECE,CWR | - | Expert | Careful | WR | Switch off packet flags | Switches off the chosen control flags of the packet, which makes the copy look odd to the server. |
| s.fooling.tcp_ts_up | tcp_ts_up | flag | - | Expert | Safe | WR | Move the timestamp first | Moves the time stamp option to the start of the option list when the packet has one. |
| s.fooling.tcp_nop_del | tcp_nop_del | flag | - | Expert | Safe | WR | Remove padding options | Deletes the empty padding options of the packet to make room in the header. |
| s.fooling.fool | fool | ident | - | Expert | Dangerous | WR | Custom disguise function | Names a function from your own startup script that disguises the packet, and a wrong name stops the method. |
| s.ipid.ip_id | ip_id | choice seq/rnd/zero/none | - | Expert | Safe | WR | Packet identifier | Chooses how the identifier number of each packet is made: counting, random, zero or untouched. |
| s.ipid.ip_id_conn | ip_id_conn | flag | - | Expert | Safe | WR | Continue identifier numbering | Keeps counting identifiers from the last number used in the same connection. |
| s.ipfrag.ipfrag | ipfrag | text 40 | - | Advanced | Careful | WR | Cut packets into fragments | Cuts the packet into two fragments at the network level, using the built-in cutter unless you name another. |
| s.ipfrag.ipfrag_disorder | ipfrag_disorder | flag | - | Advanced | Careful | WR | Send fragments in reverse | Sends the two fragments in the reverse order. |
| s.ipfrag.ipfrag_pos_udp | ipfrag_pos_udp | int 8..1400 | 8 | Advanced | Careful | WR | Fragment cut point for UDP | Where to cut a UDP packet, in bytes, and it must be a multiple of eight. |
| s.ipfrag.ipfrag_pos_tcp | ipfrag_pos_tcp | int 8..1400 | 32 | Advanced | Careful | WR | Fragment cut point for TCP | Where to cut a TCP packet, in bytes, and it must be a multiple of eight. |
| s.ipfrag.ipfrag_next | ipfrag_next | int 0..255 | - | Expert | Careful | WR | Next protocol of the second fragment | The protocol number written into the second fragment's header, which can confuse some firewalls. |
| s.reconstruct.keepsum | keepsum | flag | - | Expert | Safe | WR | Keep the original checksum | Does not recalculate the checksum, so the packet keeps the checksum it had. |
| s.reconstruct.badsum | badsum | flag | - | Advanced | Careful | WR | Break the checksum | Damages the checksum on purpose so the server drops the copy, and it is the most common disguise. |
| s.reconstruct.ip6_preserve_next | ip6_preserve_next | flag | - | Expert | Careful | WR | Keep IPv6 next-header values | Keeps the next-header values as they are instead of fixing them while rebuilding the packet. |
| s.reconstruct.ip6_last_proto | ip6_last_proto | int 0..255 | - | Expert | Careful | WR | Protocol of the last IPv6 header | Sets the protocol written in the last extra IPv6 header when next-header values are not kept. |
| s.rawsend.repeats | repeats | int 1..1000 | - | Advanced | Careful | WR | Send each packet several times | Sends each packet this many times in a row, which can help against lossy filtering and adds traffic. |
| s.rawsend.fwmark | fwmark | int 0..4294967295 | - | Expert | Careful | R | Packet mark | The mark put on packets the method sends on a router; most people should leave it alone. |

Relations:

- `s.ipid.ip_id_conn` requires `s.ipid.ip_id`
- `s.ipfrag.ipfrag_disorder` requires `s.ipfrag.ipfrag`
- `s.ipfrag.ipfrag_pos_udp` requires `s.ipfrag.ipfrag`
- `s.ipfrag.ipfrag_pos_tcp` requires `s.ipfrag.ipfrag`
- `s.ipfrag.ipfrag_next` requires `s.ipfrag.ipfrag`

Notes: `ip_autottl` and `ip_ttl` can be set together, the manual uses the fixed value when the real path length is unknown. `ip6_last_proto` matters only when `ip6_preserve_next` is not set. A row of kind `hex` and the row `ipfrag` of this table accept an empty value, which is stored as `Flag(true)` and written without a value; the engine then uses its own filler (six zero bytes, random bytes, or the built-in fragmenter). Where a hex value is given, the engine takes the digits after `0x`: `tcp_md5` takes exactly 16 bytes (32 digits), `ip6_hopbyhop`, `ip6_destopt` and `ip6_routing` take `6+8N` bytes, `ip6_ah` takes `6+4N` bytes. `ipfrag_pos_udp` and `ipfrag_pos_tcp` must be multiples of 8 (a check of `validate_config`, code `OutOfRange`). `ifout` is passed internally and is not a setting (Appendix C).

### B.8 Simple methods and packet tricks (`f`, slice 13)

A method is added to a profile as a step. In this table `f.<method>` is the method itself (kind `flag`: present means "this method is used"), and `f.<method>.<arg>` is an argument. The set rows of B.7 that a method accepts are listed in the details of the method and are not repeated here.

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| f.drop | drop | flag | - | Advanced | Dangerous | WR | Drop packets | Throws matching packets away, so by default everything it sees is lost. |
| f.send | send | flag | - | Advanced | Careful | WR | Send a copy of the packet | Sends an extra copy of the current packet, which you can disguise with the sets of B.7. |
| f.send.delay | delay | int 0..60000 | - | Advanced | Careful | WR | Delay before sending | How many milliseconds to wait before the copy is sent. |
| f.pktmod | pktmod | flag | - | Advanced | Careful | WR | Change the packet | Changes the packet itself with the disguises of B.7 and sends it on. |
| f.http_hostcase | http_hostcase | flag | - | Advanced | Careful | WR | Change the case of Host | Writes the Host word of a web request with different capital letters. |
| f.http_hostcase.spell | spell | text 16 | host | Advanced | Careful | WR | Exact spelling of Host | The exact letters used instead of the Host word, for example one capital letter. |
| f.http_domcase | http_domcase | flag | - | Advanced | Careful | WR | Change the case of the site name | Writes the site name inside a web request with a mix of capital and small letters. |
| f.http_methodeol | http_methodeol | flag | - | Advanced | Careful | WR | Add a line break before the request | Adds an empty line before the web request, which some filters do not expect. |
| f.http_unixeol | http_unixeol | flag | - | Advanced | Careful | WR | Use short line breaks | Uses the short Unix line break in a web request instead of the long one. |
| f.wsize | wsize | flag | - | Expert | Careful | WR | Shrink the window of one packet | Rewrites the receive window and its scale in the current packet so the other side sends small pieces. |
| f.wsize.wsize | wsize | int 0..65535 | - | Expert | Careful | WR | Window size | The receive window the packet announces, in bytes before scaling. |
| f.wsize.scale | scale | int 0..14 | - | Expert | Careful | WR | Window scale | How much the window is multiplied; only lowering it is allowed. |
| f.wssize | wssize | flag | - | Advanced | Careful | WR | Shrink the window of the connection | Rewrites the receive window and its scale for the whole connection so the server sends small pieces. |
| f.wssize.wsize | wsize | int 0..65535 | - | Advanced | Careful | WR | Window size | The receive window announced to the server, in bytes before scaling. |
| f.wssize.scale | scale | int 0..14 | - | Advanced | Careful | WR | Window scale | How much the window is multiplied; only lowering it is allowed. |
| f.wssize.forced_cutoff | forced_cutoff | choices @payload_types | - | Expert | Careful | WR | Stop shrinking after | The kinds of packets after which the method stops changing the window; a name that never occurs keeps it on. |
| f.rst | rst | flag | - | Advanced | Careful | WR | Send a reset packet | Sends a connection reset to the server so a filter forgets the connection. |
| f.rst.rstack | rstack | flag | - | Advanced | Careful | WR | Reset with acknowledgement | Sends the reset together with an acknowledgement instead of a plain reset. |
| f.udplen | udplen | flag | - | Advanced | Careful | WR | Change the UDP length | Makes UDP packets longer or shorter than they are so the filter reads them wrongly. |
| f.udplen.min | min | int 0..65535 | - | Advanced | Safe | WR | Smallest packet to change | Packets with less data than this are left alone. |
| f.udplen.max | max | int 0..65535 | - | Advanced | Safe | WR | Largest packet to change | Packets with more data than this are left alone. |
| f.udplen.increment | increment | int -65535..65535 | - | Advanced | Careful | WR | Length change | How many bytes to add, or take away when negative. |
| f.udplen.pattern | pattern | ident | - | Expert | Safe | WR | Fill pattern | The named data block used to fill the added bytes. |
| f.udplen.pattern_offset | pattern_offset | int 0..65535 | - | Expert | Safe | WR | Fill pattern start | Where in the pattern the filling begins. |
| f.dht_dn | dht_dn | flag | - | Expert | Careful | WR | Change a peer search message | Changes the number after the letter d in a BitTorrent peer search message. |
| f.dht_dn.dn | dn | int 0..99999 | - | Expert | Careful | WR | The number to write | The number written after the letter d in the message. |
| f.synack | synack | flag | - | Expert | Careful | WR | Send an extra connection-start reply | Sends a connection-start acknowledgement that the server did not send, which can confuse some filters. |
| f.synack_split | synack_split | flag | - | Expert | Careful | WR | Split the connection start reply | Replaces the server's connection-start reply with two packets in the chosen order. |
| f.synack_split.mode | mode | choice syn/synack/acksyn | - | Expert | Careful | WR | Split order | Chooses which packets are sent: start only, start with acknowledgement, or acknowledgement first. |

Method details to show for each (section 15, slice 13):

- `drop`: accepts `s.direction.dir`, `s.payload.payload`. Default payload `all`, direction `any`.
- `send`: accepts `s.direction.dir` and all fooling, ipid, ipfrag, reconstruct and rawsend rows. Default `ip_id` is `none`.
- `pktmod`: accepts `s.direction.dir`, fooling and ipid rows.
- `http_hostcase`, `http_domcase`, `http_methodeol`, `http_unixeol`: accept `s.direction.dir`.
- `wssize`: accepts `s.direction.dir`; `wsize` takes no sets.
- `rst`: accepts direction, payload, fooling, ipid, ipfrag, reconstruct, rawsend; default payload `known`.
- `udplen`: accepts direction and payload; default payload `known`.
- `dht_dn`: accepts direction.
- `synack`, `synack_split`: accept ipfrag, reconstruct, rawsend.

Relations:

- `f.send.delay` requires `f.send`
- `f.http_hostcase.spell` requires `f.http_hostcase`
- `f.wssize.wsize` requires `f.wssize`
- `f.wssize.scale` requires `f.wssize`
- `f.wssize.forced_cutoff` requires `f.wssize`
- `f.rst.rstack` requires `f.rst`

Notes: base helper functions of the manual (`luaexec`, `pass`, `pktdebug`, `argdebug`, `posdebug`, `detect_payload_str`, `desync_orchestrator_example`) are developer tools and are in Appendix C. A step is stored as a `Call`; the `flag` rows record which methods exist, and the argument rows hold the values.

### B.9 Fakes, splits and out-of-band data (`f`, slice 13)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| f.syndata | syndata | flag | - | Advanced | Careful | WR | Put data into the connection start | Adds fake data to the very first packet of a connection, which the real server ignores. |
| f.syndata.blob | blob | ident | - | Advanced | Careful | WR | Data to use | The named data block sent as the fake data; it must fit in one packet. |
| f.syndata.tls_mod | tls_mod | choices rnd,dupsid,rndsni,sni,padencap | - | Advanced | Careful | WR | Change the fake secure-site message | Changes the fake message so it looks like another secure-site request. |
| f.tls_client_hello_clone | tls_client_hello_clone | flag | - | Expert | Careful | WR | Copy and edit a secure-site message | Makes a changed copy of the real first secure-site message and keeps it under a name for later methods. |
| f.tls_client_hello_clone.blob | blob | ident | - | Expert | Careful | WR | Name for the result | The named data block that receives the changed copy. |
| f.tls_client_hello_clone.fallback | fallback | ident | - | Expert | Safe | WR | Data to use if copying fails | The named data block used when the packet is not a valid secure-site message. |
| f.tls_client_hello_clone.sni_del_ext | sni_del_ext | flag | - | Expert | Careful | WR | Remove the site name field | Removes the whole site name field from the copy and ignores the other site name options. |
| f.tls_client_hello_clone.sni_del | sni_del | flag | - | Expert | Careful | WR | Remove all site names | Removes every site name inside the field of the copy. |
| f.tls_client_hello_clone.sni_snt | sni_snt | int 0..255 | - | Expert | Careful | WR | Change the type of existing names | Replaces the name type number of every site name that is already there. |
| f.tls_client_hello_clone.sni_snt_new | sni_snt_new | int 0..255 | - | Expert | Careful | WR | Type of added names | The name type number given to site names that are added. |
| f.tls_client_hello_clone.sni_first | sni_first | domains | - | Expert | Careful | WR | Add a site name at the start | Adds this site name at the beginning of the list of names in the copy. |
| f.tls_client_hello_clone.sni_last | sni_last | domains | - | Expert | Careful | WR | Add a site name at the end | Adds this site name at the end of the list of names in the copy. |
| f.fake | fake | flag | - | Basic | Careful | WR | Send a fake packet first | Sends a decoy packet before the real one so the filter reads the decoy and loses track. |
| f.fake.blob | blob | ident | - | Basic | Careful | WR | Fake packet contents | The named data block used as the decoy; the standard secure-site, web and QUIC decoys come with zapret2. |
| f.fake.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.fake.tls_mod | tls_mod | choices rnd,dupsid,rndsni,sni,padencap | - | Advanced | Careful | WR | Change the fake secure-site message | Changes the decoy so it looks like another secure-site request. |
| f.multisplit | multisplit | flag | - | Basic | Careful | WR | Cut the request in pieces | Cuts the first request into several pieces sent one after another, so the filter cannot read the site name. |
| f.multisplit.pos | pos | markers | 2 | Basic | Careful | WR | Where to cut | The places where the request is cut, for example after the second byte or in the middle of the site name. |
| f.multisplit.seqovl | seqovl | int 0..65535 | - | Expert | Careful | WR | Overlap before the window | Adds a filler piece in front that reaches back beyond the receive window, in bytes. |
| f.multisplit.seqovl_pattern | seqovl_pattern | ident | - | Expert | Safe | WR | Overlap filler | The named data block used to fill the overlap, zeros by default. |
| f.multisplit.blob | blob | ident | - | Expert | Careful | WR | Use this data instead | Replaces the real request with this named data block before cutting. |
| f.multisplit.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.multisplit.nodrop | nodrop | flag | - | Expert | Careful | WR | Keep the original packet too | Does not discard the original packet, so the pieces and the original are all sent. |
| f.multidisorder | multidisorder | flag | - | Basic | Careful | WR | Cut the request and reverse the pieces | Cuts the first request into pieces and sends them in reverse order, which the server puts back together. |
| f.multidisorder.pos | pos | markers | 2 | Basic | Careful | WR | Where to cut | The places where the request is cut, for example after the second byte or in the middle of the site name. |
| f.multidisorder.seqovl | seqovl | marker | - | Expert | Careful | WR | Overlap before the window | Adds a filler piece in front that reaches back beyond the receive window. |
| f.multidisorder.seqovl_pattern | seqovl_pattern | ident | - | Expert | Safe | WR | Overlap filler | The named data block used to fill the overlap, zeros by default. |
| f.multidisorder.blob | blob | ident | - | Expert | Careful | WR | Use this data instead | Replaces the real request with this named data block before cutting. |
| f.multidisorder.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.multidisorder.nodrop | nodrop | flag | - | Expert | Careful | WR | Keep the original packet too | Does not discard the original packet, so the pieces and the original are all sent. |
| f.multidisorder_legacy | multidisorder_legacy | flag | - | Expert | Careful | WR | Reverse pieces, older way | The older way of cutting and reversing, kept for compatibility with earlier recipes. |
| f.multidisorder_legacy.pos | pos | markers | 2 | Expert | Careful | WR | Where to cut | The places where the request is cut. |
| f.multidisorder_legacy.seqovl | seqovl | marker | - | Expert | Careful | WR | Overlap before the window | Adds a filler piece in front that reaches back beyond the receive window. |
| f.multidisorder_legacy.seqovl_pattern | seqovl_pattern | ident | - | Expert | Safe | WR | Overlap filler | The named data block used to fill the overlap, zeros by default. |
| f.multidisorder_legacy.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.fakedsplit | fakedsplit | flag | - | Advanced | Careful | WR | Cut in two with fake parts between | Cuts the request in two and sends fake pieces around the real ones. |
| f.fakedsplit.pos | pos | marker | 2 | Advanced | Careful | WR | Where to cut | The single place where the request is cut. |
| f.fakedsplit.seqovl | seqovl | int 0..65535 | - | Expert | Careful | WR | Overlap before the window | Adds a filler piece in front that reaches back beyond the receive window, in bytes. |
| f.fakedsplit.seqovl_pattern | seqovl_pattern | ident | - | Expert | Safe | WR | Overlap filler | The named data block used to fill the overlap, zeros by default. |
| f.fakedsplit.blob | blob | ident | - | Expert | Careful | WR | Use this data instead | Replaces the real request with this named data block before cutting. |
| f.fakedsplit.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.fakedsplit.nodrop | nodrop | flag | - | Expert | Careful | WR | Keep the original packet too | Does not discard the original packet, so the pieces and the original are all sent. |
| f.fakedsplit.nofake1 | nofake1 | flag | - | Expert | Safe | WR | Skip the first fake piece | Leaves out the first of the fake pieces. |
| f.fakedsplit.nofake2 | nofake2 | flag | - | Expert | Safe | WR | Skip the second fake piece | Leaves out the second of the fake pieces. |
| f.fakedsplit.nofake3 | nofake3 | flag | - | Expert | Safe | WR | Skip the third fake piece | Leaves out the third of the fake pieces. |
| f.fakedsplit.nofake4 | nofake4 | flag | - | Expert | Safe | WR | Skip the fourth fake piece | Leaves out the fourth of the fake pieces. |
| f.fakedsplit.pattern | pattern | ident | - | Expert | Safe | WR | Fake piece filler | The named data block used to fill the fake pieces, zeros by default. |
| f.fakeddisorder | fakeddisorder | flag | - | Advanced | Careful | WR | Cut in two, reverse, with fake parts | Cuts the request in two, sends the pieces in reverse order and adds fake pieces around them. |
| f.fakeddisorder.pos | pos | marker | 2 | Advanced | Careful | WR | Where to cut | The single place where the request is cut. |
| f.fakeddisorder.seqovl | seqovl | marker | - | Expert | Careful | WR | Overlap before the window | Adds a filler piece in front that reaches back beyond the receive window. |
| f.fakeddisorder.seqovl_pattern | seqovl_pattern | ident | - | Expert | Safe | WR | Overlap filler | The named data block used to fill the overlap, zeros by default. |
| f.fakeddisorder.blob | blob | ident | - | Expert | Careful | WR | Use this data instead | Replaces the real request with this named data block before cutting. |
| f.fakeddisorder.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.fakeddisorder.nodrop | nodrop | flag | - | Expert | Careful | WR | Keep the original packet too | Does not discard the original packet, so the pieces and the original are all sent. |
| f.fakeddisorder.nofake1 | nofake1 | flag | - | Expert | Safe | WR | Skip the first fake piece | Leaves out the first of the fake pieces. |
| f.fakeddisorder.nofake2 | nofake2 | flag | - | Expert | Safe | WR | Skip the second fake piece | Leaves out the second of the fake pieces. |
| f.fakeddisorder.nofake3 | nofake3 | flag | - | Expert | Safe | WR | Skip the third fake piece | Leaves out the third of the fake pieces. |
| f.fakeddisorder.nofake4 | nofake4 | flag | - | Expert | Safe | WR | Skip the fourth fake piece | Leaves out the fourth of the fake pieces. |
| f.fakeddisorder.pattern | pattern | ident | - | Expert | Safe | WR | Fake piece filler | The named data block used to fill the fake pieces, zeros by default. |
| f.hostfakesplit | hostfakesplit | flag | - | Advanced | Careful | WR | Hide the site name between fake names | Surrounds the real site name with a fake one, so the filter reads the wrong name. |
| f.hostfakesplit.host | host | text 64 | - | Advanced | Careful | WR | Fake site name pattern | The pattern for the fake site name; a random name is made from it. |
| f.hostfakesplit.midhost | midhost | marker | - | Advanced | Careful | WR | Extra cut inside the site name | A place for one more cut inside the piece that holds the real site name. |
| f.hostfakesplit.disorder_after | disorder_after | marker | - | Advanced | Careful | WR | Reverse the last pieces | A place for one more cut of the last real piece, after which pieces are sent in reverse order. |
| f.hostfakesplit.nofake1 | nofake1 | flag | - | Expert | Safe | WR | Skip the first fake piece | Leaves out the first of the fake pieces. |
| f.hostfakesplit.nofake2 | nofake2 | flag | - | Expert | Safe | WR | Skip the second fake piece | Leaves out the second of the fake pieces. |
| f.hostfakesplit.blob | blob | ident | - | Expert | Careful | WR | Use this data instead | Replaces the real request with this named data block before cutting. |
| f.hostfakesplit.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.hostfakesplit.nodrop | nodrop | flag | - | Expert | Careful | WR | Keep the original packet too | Does not discard the original packet, so the pieces and the original are all sent. |
| f.tcpseg | tcpseg | flag | - | Expert | Careful | WR | Send one part of the request | Sends only the part of the request between two places and sends it as its own packet. |
| f.tcpseg.pos | pos | markers | - | Expert | Careful | WR | Start and end of the part | Two places that mark where the part starts and where it ends. |
| f.tcpseg.seqovl | seqovl | int 0..65535 | - | Expert | Careful | WR | Overlap before the window | Adds a filler piece in front that reaches back beyond the receive window, in bytes. |
| f.tcpseg.seqovl_pattern | seqovl_pattern | ident | - | Expert | Safe | WR | Overlap filler | The named data block used to fill the overlap, zeros by default. |
| f.tcpseg.blob | blob | ident | - | Expert | Careful | WR | Use this data instead | Replaces the real request with this named data block before cutting. |
| f.tcpseg.optional | optional | flag | - | Expert | Safe | WR | Skip if the data is missing | Does nothing instead of failing when the named data block does not exist. |
| f.oob | oob | flag | - | Advanced | Dangerous | WR | Add an urgent byte | Inserts one urgent byte into the stream, and it breaks connections when combined with methods that resend the request. |
| f.oob.char | char | text 1 | - | Advanced | Careful | WR | Urgent byte as a character | The character used as the urgent byte. |
| f.oob.byte | byte | int 0..255 | - | Advanced | Careful | WR | Urgent byte as a number | The number used as the urgent byte. |
| f.oob.urp | urp | marker | b | Advanced | Careful | WR | Place of the urgent byte | Where the urgent byte goes: at the start, at the end or at a chosen place. |

Method details (shown with each method, section 15, slice 13):

- `syndata`: accepts fooling, ipfrag, reconstruct, rawsend. Works before the site name is known.
- `fake`: accepts direction, payload, fooling, ipid, ipfrag, reconstruct, rawsend. Default payload `known`. The decoy can be any length, it is cut into packets by itself.
- `multisplit`, `multidisorder`, `multidisorder_legacy`: accept direction, payload, fooling, ipid, ipfrag, reconstruct, rawsend (legacy has no `blob` and `nodrop`). Default payload `known`.
- `fakedsplit`, `fakeddisorder`: accept direction, payload, fooling, ipid, reconstruct, rawsend; only `tcp_ts_up` is applied to the real pieces and everything else to the fake pieces; `ipfrag` is not used; default payload `known`.
- `hostfakesplit`: accepts direction, payload, fooling, ipid, reconstruct, rawsend; default payload `known`.
- `tcpseg`: accepts direction, payload, fooling, ipid, ipfrag, reconstruct, rawsend; default payload `known`.
- `oob`: accepts fooling, ipid, ipfrag, reconstruct, rawsend; no payload filter and no list filter (the manual: inserting the byte cannot be stopped midway). It cannot be combined with `multisplit`, `multidisorder`, `fakedsplit`, `fakeddisorder` and the like in one profile.
- The `tls_mod` list item `sni` is written `sni=<domain>` and takes a domain; the other items take no value. The choices have these plain titles: `rnd` fill the random fields with random bytes, `dupsid` copy the session identifier, `rndsni` replace the site name with a random one, `sni` replace the site name with a name you give, `padencap` put the payload into the padding.

Relations:

- `f.oob` conflicts with `f.multisplit`
- `f.oob` conflicts with `f.multidisorder`
- `f.oob` conflicts with `f.multidisorder_legacy`
- `f.oob` conflicts with `f.fakedsplit`
- `f.oob` conflicts with `f.fakeddisorder`
- `f.oob` conflicts with `f.hostfakesplit`
- `f.oob.char` conflicts with `f.oob.byte`
- `f.fake.blob` requires `f.fake`
- `f.hostfakesplit.host` requires `f.hostfakesplit`

Notes: `pos` and `seqovl` grammar differ per method as the manual says: a list of markers for `multisplit`, `multidisorder` and `multidisorder_legacy`; one marker for `fakedsplit`, `fakeddisorder` and `oob urp`; two markers for `tcpseg`. In `multisplit` and `fakedsplit` `seqovl` is a number, in the others a marker. A marker is the grammar of section 8 (absolute positive or negative number, or `method`, `host`, `endhost`, `sld`, `endsld`, `midsld`, `sniext`, `extlen`, with an optional offset). The `f.<method>` rows are what the person adds as steps; the `f.<method>.<arg>` rows exist only while the method is in the profile. The `nofake` rows are single flags, one row each.

### B.10 Orchestrators and conditions (`f`, slice 14)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| f.circular | circular | flag | - | Advanced | Careful | WR | Switch strategy when a site fails | Watches whether a site keeps failing and moves to the next strategy of the profile when it does. |
| f.repeater | repeater | flag | - | Advanced | Careful | WR | Repeat the next methods | Runs the methods that follow several times in a row. |
| f.repeater.instances | instances | int 1..100 | - | Advanced | Safe | WR | How many methods to repeat | How many of the following methods are repeated. |
| f.repeater.repeats | repeats | int 1..1000 | - | Advanced | Careful | WR | Number of repeats | How many times the group is run. |
| f.repeater.stop | stop | flag | - | Expert | Safe | WR | Do not also run them once | Stops the repeated methods from also running once on their own afterwards. |
| f.repeater.clear | clear | flag | - | Expert | Safe | WR | Forget the plan after repeating | Clears the remaining run plan once the repeats are done. |
| f.repeater.iff | iff | choice cond_true/cond_false/cond_random/cond_payload_str/cond_tcp_has_ts | - | Expert | Safe | WR | Repeat only while this is true | The condition that must hold for another round to happen. |
| f.repeater.neg | neg | flag | - | Expert | Safe | WR | Invert the repeat condition | Repeats while the condition is not true. |
| f.condition | condition | flag | - | Advanced | Careful | WR | Run the next methods only if | Runs the methods that follow only when a condition is true. |
| f.condition.iff | iff | choice cond_true/cond_false/cond_random/cond_payload_str/cond_tcp_has_ts | - | Advanced | Safe | WR | Condition | The test that decides whether the following methods run. |
| f.condition.neg | neg | flag | - | Advanced | Safe | WR | Invert the condition | Runs the following methods when the condition is not true. |
| f.condition.instances | instances | int 1..100 | - | Advanced | Safe | WR | How many methods it covers | How many of the following methods depend on the condition, and all of them when empty. |
| f.per_instance_condition | per_instance_condition | flag | - | Expert | Careful | WR | Give each method its own condition | Lets each following method carry its own condition, instead of one for the whole group. |
| f.per_instance_condition.instances | instances | int 1..100 | - | Expert | Safe | WR | How many methods it covers | How many of the following methods carry their own condition, and all of them when empty. |
| f.stopif | stopif | flag | - | Advanced | Careful | WR | Stop the methods if | Skips the rest of the methods of this packet when a condition is true. |
| f.stopif.iff | iff | choice cond_true/cond_false/cond_random/cond_payload_str/cond_tcp_has_ts | - | Advanced | Safe | WR | Condition | The test that decides whether the remaining methods are skipped. |
| f.stopif.neg | neg | flag | - | Advanced | Safe | WR | Invert the condition | Skips the remaining methods when the condition is not true. |
| f.cond_random.percent | percent | int 0..100 | 50 | Advanced | Safe | WR | Chance in percent | How often the random condition counts as true. |
| f.cond_payload_str.pattern | pattern | text 64 | - | Advanced | Safe | WR | Text to look for | The text that must appear in the packet for the condition to be true. |
| f.inst.cond | cond | choice cond_true/cond_false/cond_random/cond_payload_str/cond_tcp_has_ts | - | Expert | Safe | WR | Condition of this method | The condition that this single method needs before it runs. |
| f.inst.cond_neg | cond_neg | flag | - | Expert | Safe | WR | Invert the condition of this method | This method runs when its condition is not true. |
| f.inst.strategy | strategy | int 1..99 | - | Advanced | Safe | WR | Strategy number | The number of the strategy this method belongs to when the profile rotates strategies. |
| f.inst.final | final | flag | - | Advanced | Safe | WR | Last strategy | Marks this strategy as the last one, so the rotation stops here instead of starting again. |

Condition titles shown to the person: `cond_true` always, `cond_false` never, `cond_random` by chance, `cond_payload_str` when the packet contains text, `cond_tcp_has_ts` when the packet has a time stamp.

Relations:

- `f.repeater.instances` requires `f.repeater`
- `f.repeater.repeats` requires `f.repeater`
- `f.repeater.stop` requires `f.repeater`
- `f.repeater.clear` requires `f.repeater`
- `f.repeater.iff` requires `f.repeater`
- `f.repeater.neg` requires `f.repeater.iff`
- `f.condition.iff` requires `f.condition`
- `f.condition.neg` requires `f.condition.iff`
- `f.condition.instances` requires `f.condition`
- `f.per_instance_condition.instances` requires `f.per_instance_condition`
- `f.stopif.iff` requires `f.stopif`
- `f.stopif.neg` requires `f.stopif.iff`
- `f.inst.cond_neg` requires `f.inst.cond`
- `f.inst.final` requires `f.inst.strategy`

Notes: `iff` values in the file are the function names without the word "function". The `cond_lua` condition is not part of the catalog (Appendix C). `f.inst.*` rows are arguments that any method inside a rotation can carry; the compiler writes them on the method that has them. Strategy numbers are continuous from 1 (slice 14).

### B.11 Failure detection and host memory (`a`, slice 14)

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| a.hostkey.reqhost | reqhost | flag | - | Expert | Safe | WR | Need a site name | Counts failures only for sites whose name is known, not for bare addresses. |
| a.hostkey.nld | nld | int 1..10 | - | Expert | Safe | WR | Keep this many name parts | Shortens the site name to this many parts from the right before it is remembered. |
| a.record.key | key | ident | - | Expert | Safe | WR | Memory slot name | The name under which results for this method are remembered, and the method name by default. |
| a.record.hostkey | hostkey | ident | - | Expert | Dangerous | WR | Custom site key function | Names a function from your own startup script that turns a site into a key, and a wrong name stops the method. |
| a.check.success_detector | success_detector | ident | - | Expert | Dangerous | WR | Custom success test | Names a function from your own startup script that decides a connection worked, and a wrong name stops the method. |
| a.check.failure_detector | failure_detector | ident | - | Expert | Dangerous | WR | Custom failure test | Names a function from your own startup script that decides a connection failed, and a wrong name stops the method. |
| a.check.fails | fails | int 1..1000 | 3 | Advanced | Safe | WR | Failures before switching | How many failures in a row make the rotation move to the next strategy. |
| a.check.maxtime | maxtime | int 1..86400 | 60 | Advanced | Safe | WR | Time window for failures | The longest pause in seconds between failures before the count starts again. |
| a.success.maxseq | maxseq | int 1..2147483647 | 32768 | Expert | Safe | WR | Success after sending this much | The connection counts as working once this many bytes were sent without stalling. |
| a.success.inseq | inseq | int 1..2147483647 | 4096 | Expert | Safe | WR | Success after receiving this much | The connection counts as working once this many bytes arrived, which a filter's reply would not send. |
| a.success.udp_out | udp_out | int 1..1000 | - | Expert | Safe | WR | UDP success: packets sent | For UDP, at least one packet must have gone out, and this sets how many. |
| a.success.udp_in | udp_in | int 0..1000 | - | Expert | Safe | WR | UDP success: packets received | For UDP, more packets than this must come back for the connection to count as working. |
| a.failure.maxseq | maxseq | int 1..2147483647 | 32768 | Expert | Safe | WR | Watch repeated sends up to | Repeated sends are counted only within this many bytes of the connection. |
| a.failure.retrans | retrans | int 1..1000 | 3 | Advanced | Safe | WR | Repeated sends that count as failure | How many times data may be sent again before it counts as a failure. |
| a.failure.reset | reset | flag | - | Advanced | Careful | WR | Cut stalled connections | Closes a stalled connection when a failure is detected so the page retries at once. |
| a.failure.inseq | inseq | int 1..2147483647 | 4096 | Expert | Safe | WR | Watch for resets up to | Resets and redirects are treated as failures only within this many received bytes. |
| a.failure.no_rst | no_rst | flag | - | Expert | Safe | WR | Ignore reset packets | Does not count a connection reset as a failure. |
| a.failure.no_http_redirect | no_http_redirect | flag | - | Expert | Safe | WR | Ignore web redirects | Does not count a web redirect as a failure. |
| a.failure.udp_out | udp_out | int 1..1000 | - | Expert | Safe | WR | UDP failure: packets sent | A UDP connection counts as failed when at least this many packets went out. |
| a.failure.udp_in | udp_in | int 0..1000 | - | Expert | Safe | WR | UDP failure: packets received | A UDP connection counts as failed when no more than this many packets came back. |

Relations:

- `a.hostkey.nld` requires `a.hostkey.reqhost`
- `a.check.fails` requires `f.circular`
- `a.check.maxtime` requires `f.circular`
- `a.success.maxseq` requires `f.circular`
- `a.failure.retrans` requires `f.circular`

Notes: the detector rows belong to the same `circular` method as B.10 and are written into its `--lua-desync` value. A row with a function name (`hostkey`, `success_detector`, `failure_detector`) accepts only an identifier that the person's own startup script defines (the program cannot check it, so `Dangerous`). The automatic list of B.6 uses the same detector idea with its own settings; keep both explanations side by side in the details.

---

### B.12 Router configuration file (`o`, slice 15)

The variables of the OpenWrt `config` file of zapret2. The compiler writes each set variable as `NAME="value"`, and list values entered with commas are written with spaces where the file expects them.

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| o.tmpdir | TMPDIR | path | - | Expert | Safe | R | Temporary folder | A folder for temporary files, useful when the router has too little free memory in its default one. |
| o.ws_user | WS_USER | text 32 | - | Expert | Careful | R | User that runs the engine | The system user account the engine runs under, found automatically when left empty. |
| o.fwtype | FWTYPE | choice iptables/nftables | - | Advanced | Careful | R | Firewall type | Chooses the router firewall system, and it is detected automatically when left empty. |
| o.postnat | POSTNAT | bool01 | 1 | Expert | Careful | R | Capture after address translation | Captures packets after the router has translated addresses, which only applies to the newer firewall. |
| o.set_maxelem | SET_MAXELEM | int 1000..16777216 | 522288 | Expert | Safe | R | Largest address set | The most entries one address set may hold, which matters on routers with little memory. |
| o.ipset_hook | IPSET_HOOK | path | - | Expert | Dangerous | R | Address list hook script | A script that returns extra addresses for each set, and it runs on the router with full rights. |
| o.mdig_threads | MDIG_THREADS | int 1..200 | 30 | Expert | Safe | R | Parallel name lookups | How many name lookups run at the same time when site lists are turned into addresses. |
| o.mdig_eagain | MDIG_EAGAIN | int 0..100 | 10 | Expert | Safe | R | Lookup retries | How many times a name lookup is tried again after a temporary failure. |
| o.mdig_eagain_delay | MDIG_EAGAIN_DELAY | int 0..60000 | 500 | Expert | Safe | R | Pause between lookup retries | How many milliseconds to wait before a name lookup is tried again. |
| o.autohostlist_incoming_maxseq | AUTOHOSTLIST_INCOMING_MAXSEQ | int 1..2147483647 | 4096 | Expert | Safe | R | Stop watching replies after this point | After this many bytes received a site counts as working and its failure count resets. |
| o.autohostlist_retrans_maxseq | AUTOHOSTLIST_RETRANS_MAXSEQ | int 1..2147483647 | 32768 | Expert | Safe | R | Stop watching sends after this point | After this many bytes sent the router stops looking for repeated sends in that connection. |
| o.autohostlist_retrans_threshold | AUTOHOSTLIST_RETRANS_THRESHOLD | int 1..1000 | 3 | Advanced | Safe | R | Repeated sends that count as a failure | How many times data may be sent again in one connection before it counts as a failure. |
| o.autohostlist_retrans_reset | AUTOHOSTLIST_RETRANS_RESET | bool01 | 1 | Advanced | Careful | R | Cut stalled connections | Closes a stalled connection when a failure is detected, so the page retries at once. |
| o.autohostlist_fail_threshold | AUTOHOSTLIST_FAIL_THRESHOLD | int 1..1000 | 3 | Advanced | Safe | R | Failures before a site is added | How many failures in a row make the router add a site to the automatic list. |
| o.autohostlist_fail_time | AUTOHOSTLIST_FAIL_TIME | int 1..86400 | 60 | Advanced | Safe | R | Time window for failures | The longest pause in seconds between failures before the failure count starts again. |
| o.autohostlist_udp_in | AUTOHOSTLIST_UDP_IN | int 0..1000 | 1 | Expert | Safe | R | UDP failure: packets received | A UDP connection counts as failed when no more than this many packets came back. |
| o.autohostlist_udp_out | AUTOHOSTLIST_UDP_OUT | int 1..1000 | 4 | Expert | Safe | R | UDP failure: packets sent | A UDP connection counts as failed when at least this many packets went out. |
| o.autohostlist_debuglog | AUTOHOSTLIST_DEBUGLOG | bool01 | 0 | Advanced | Safe | R | Automatic list log | Writes a log of the automatic list decisions to a file in the list folder. |
| o.gzip_lists | GZIP_LISTS | bool01 | 1 | Expert | Safe | R | Compress generated lists | Compresses the lists the router generates, which saves space on small devices. |
| o.desync_mark | DESYNC_MARK | hex | 0x40000000 | Expert | Careful | R | Loop prevention mark | The packet mark that stops the program from handling its own packets again. |
| o.desync_mark_postnat | DESYNC_MARK_POSTNAT | hex | 0x20000000 | Expert | Careful | R | Mark for after-translation capture | The packet mark used to tag connections when capture happens after address translation. |
| o.filter_mark | FILTER_MARK | hex | - | Expert | Careful | R | Capture only marked packets | When set, only packets that carry this mark are captured, which lets other software choose what to unblock. |
| o.nfqws2_enable | NFQWS2_ENABLE | bool01 | 0 | Basic | Careful | R | Turn the engine on | Starts the standard engine on the router with the strategy of this configuration. |
| o.nfqws2_ports_tcp | NFQWS2_PORTS_TCP | ports | 80,443 | Basic | Careful | R | TCP ports to capture | The connection ports the router sends to the engine, and 443 covers secure websites. |
| o.nfqws2_ports_udp | NFQWS2_PORTS_UDP | ports | 443 | Basic | Careful | R | UDP ports to capture | The connectionless ports the router sends to the engine, and 443 covers the QUIC web protocol. |
| o.nfqws2_tcp_pkt_out | NFQWS2_TCP_PKT_OUT | int 0..100000 | 20 | Expert | Careful | R | TCP packets captured going out | Only the first packets of each connection going out are sent to the engine, up to this number. |
| o.nfqws2_tcp_pkt_in | NFQWS2_TCP_PKT_IN | int 0..100000 | 10 | Expert | Careful | R | TCP packets captured coming in | Only the first packets of each connection coming in are sent to the engine, up to this number. |
| o.nfqws2_udp_pkt_out | NFQWS2_UDP_PKT_OUT | int 0..100000 | 5 | Expert | Careful | R | UDP packets captured going out | Only the first UDP packets of each exchange going out are sent to the engine, up to this number. |
| o.nfqws2_udp_pkt_in | NFQWS2_UDP_PKT_IN | int 0..100000 | 3 | Expert | Careful | R | UDP packets captured coming in | Only the first UDP packets of each exchange coming in are sent to the engine, up to this number. |
| o.nfqws2_ports_tcp_keepalive | NFQWS2_PORTS_TCP_KEEPALIVE | ports | - | Expert | Careful | R | TCP ports without the packet limit | On these TCP ports the limit on captured outgoing packets is switched off, for long-lived connections. |
| o.nfqws2_ports_udp_keepalive | NFQWS2_PORTS_UDP_KEEPALIVE | ports | - | Expert | Careful | R | UDP ports without the packet limit | On these UDP ports the limit on captured outgoing packets is switched off, for long-lived exchanges. |
| o.mode_filter | MODE_FILTER | choice none/ipset/hostlist/autohostlist | none | Basic | Careful | R | Which traffic is processed | Chooses whether the engine handles all traffic, only listed addresses, only listed sites, or sites it learns about. |
| o.flowoffload | FLOWOFFLOAD | choice donttouch/none/software/hardware | donttouch | Advanced | Careful | R | Fast forwarding of connections | Chooses whether the router speeds up forwarding in a way that can bypass the engine. |
| o.openwrt_lan | OPENWRT_LAN | text 200 | - | Advanced | Careful | R | Home network interfaces | The router's own network names for your home side, separated by commas, such as lan. |
| o.openwrt_wan4 | OPENWRT_WAN4 | text 200 | - | Advanced | Careful | R | Internet interfaces for IPv4 | The router's own network names for the internet side over IPv4, separated by commas. |
| o.openwrt_wan6 | OPENWRT_WAN6 | text 200 | - | Advanced | Careful | R | Internet interfaces for IPv6 | The router's own network names for the internet side over IPv6, separated by commas. |
| o.init_apply_fw | INIT_APPLY_FW | bool01 | 1 | Expert | Careful | R | Let the scripts set up the firewall | When switched off, the startup scripts leave the firewall alone and you must set it up yourself. |
| o.init_fw_pre_up_hook | INIT_FW_PRE_UP_HOOK | path | - | Expert | Dangerous | R | Script before the firewall starts | A script that runs on the router before the firewall rules are added, with full rights. |
| o.init_fw_post_up_hook | INIT_FW_POST_UP_HOOK | path | - | Expert | Dangerous | R | Script after the firewall starts | A script that runs on the router after the firewall rules are added, with full rights. |
| o.init_fw_pre_down_hook | INIT_FW_PRE_DOWN_HOOK | path | - | Expert | Dangerous | R | Script before the firewall stops | A script that runs on the router before the firewall rules are removed, with full rights. |
| o.init_fw_post_down_hook | INIT_FW_POST_DOWN_HOOK | path | - | Expert | Dangerous | R | Script after the firewall stops | A script that runs on the router after the firewall rules are removed, with full rights. |
| o.disable_ipv4 | DISABLE_IPV4 | bool01 | - | Advanced | Careful | R | Leave IPv4 alone | The engine does not touch IPv4 traffic, so only IPv6 is processed. |
| o.disable_ipv6 | DISABLE_IPV6 | bool01 | 1 | Advanced | Careful | R | Leave IPv6 alone | The engine does not touch IPv6 traffic, and the shipped configuration switches this on. |
| o.filter_ttl_expired_icmp | FILTER_TTL_EXPIRED_ICMP | bool01 | 1 | Expert | Careful | R | Hide time-exceeded replies | Hides the replies that short-lived fake packets cause, so your tools do not show them. |
| o.getlist | GETLIST | path | - | Expert | Dangerous | R | List download script | The script that fetches your lists on the router, and it runs with full rights. |

Relations:

- `o.mode_filter` requires `o.nfqws2_enable`
- `o.nfqws2_ports_tcp` requires `o.nfqws2_enable`
- `o.nfqws2_ports_udp` requires `o.nfqws2_enable`
- `o.autohostlist_fail_threshold` requires `o.mode_filter`
- `o.autohostlist_fail_time` requires `o.mode_filter`
- `o.autohostlist_retrans_threshold` requires `o.mode_filter`
- `o.autohostlist_retrans_reset` requires `o.mode_filter`
- `o.autohostlist_retrans_maxseq` requires `o.mode_filter`
- `o.autohostlist_incoming_maxseq` requires `o.mode_filter`
- `o.autohostlist_udp_in` requires `o.mode_filter`
- `o.autohostlist_udp_out` requires `o.mode_filter`
- `o.autohostlist_debuglog` requires `o.mode_filter`
- `o.desync_mark_postnat` requires `o.postnat`

Notes: `NFQWS2_OPT` is generated from the profiles and is not a row (Appendix C). The shipped `config.default` sets `DISABLE_IPV6=1`; the Router screen shows a notice when a profile uses IPv6 settings while this is on. `OPENWRT_LAN` and the two WAN variables take router interface names such as `lan`, not Linux device names such as `br-lan`. Values that contain spaces in the original file (`IPSET_OPT`, `IP2NET_OPT4`, `IP2NET_OPT6`) are in Appendix C.

### B.13 blockcheck2 variables (`b`, slice 15)

The shell variables of the router-side check program `blockcheck2`. They are written as `NAME=value` pairs before the command, with every value quoted. Domain and address lists are entered with commas and written separated by spaces. Rows whose title says "Skip" switch single test groups off.

| id | option | kind | default | level | risk | on | title | plain |
| -- | ------ | ---- | ------- | ----- | ---- | -- | ----- | ----- |
| b.curl | CURL | path | - | Expert | Safe | R | Path of curl | The location of the curl program the check uses. |
| b.curl_max_time | CURL_MAX_TIME | int 1..600 | - | Advanced | Safe | R | Time limit per request | How many seconds one test request may take before it counts as failed. |
| b.curl_max_time_quic | CURL_MAX_TIME_QUIC | int 1..600 | - | Advanced | Safe | R | Time limit for QUIC requests | How many seconds a QUIC test request may take, and the normal limit is used when empty. |
| b.curl_max_time_doh | CURL_MAX_TIME_DOH | int 1..600 | - | Expert | Safe | R | Time limit for encrypted name lookups | How many seconds a request to an encrypted name server may take. |
| b.curl_cmd | CURL_CMD | bool01 | - | Advanced | Safe | R | Show the curl commands | Prints the exact curl commands the check runs, which helps when you want to repeat one by hand. |
| b.curl_opt | CURL_OPT | text 64 | - | Expert | Careful | R | Extra curl option | One more option for curl, for example one that ignores certificate errors; it cannot contain spaces. |
| b.curl_https_get | CURL_HTTPS_GET | bool01 | - | Advanced | Safe | R | Download whole pages for HTTPS | Fetches the whole page instead of only its header, which shows problems with large downloads. |
| b.curl_pad | CURL_PAD | int 0..1000000 | - | Expert | Safe | R | Pad requests with junk | Adds this many bytes of junk headers to each request to test limits on the size of a connection. |
| b.pad_max_header | PAD_MAX_HEADER | int 1..65536 | - | Expert | Safe | R | Largest junk header | The longest data field of one junk header used for padding, in bytes. |
| b.pace | PACE | int 0..60000 | - | Advanced | Safe | R | Minimum time per request | The least number of milliseconds one request takes, so the check does not hammer a site. |
| b.domains | DOMAINS | domains | - | Basic | Safe | R | Sites to test | The sites the check tries, written separated by commas, and a site can carry an address path. |
| b.test | TEST | text 40 | - | Advanced | Safe | R | Name of the test | Which set of tests to run, by its folder name, and the standard set is the usual choice. |
| b.ipvs | IPVS | choice 4/6/46 | - | Basic | Safe | R | Internet protocol versions | Chooses whether the check runs over IPv4, IPv6 or both. |
| b.enable_http | ENABLE_HTTP | bool01 | - | Advanced | Safe | R | Test plain web pages | Includes the test for ordinary unencrypted web pages. |
| b.enable_https_tls12 | ENABLE_HTTPS_TLS12 | bool01 | - | Basic | Safe | R | Test secure sites, older way | Includes the test for secure websites with the older version of the secure protocol. |
| b.enable_https_tls13 | ENABLE_HTTPS_TLS13 | bool01 | - | Basic | Safe | R | Test secure sites, newer way | Includes the test for secure websites with the newer version of the secure protocol. |
| b.enable_http3 | ENABLE_HTTP3 | bool01 | - | Basic | Safe | R | Test QUIC | Includes the test for the QUIC web protocol. |
| b.repeats | REPEATS | int 1..20 | - | Advanced | Safe | R | Attempts per test | How many times each test is tried, and more attempts show whether a strategy is stable. |
| b.parallel | PARALLEL | bool01 | - | Expert | Careful | R | Run attempts in parallel | Runs several attempts at once, which is faster but can overload a site and give wrong results. |
| b.scanlevel | SCANLEVEL | choice quick/standard/force | - | Basic | Safe | R | How thorough the check is | Chooses between a quick check, a standard one and trying everything. |
| b.batch | BATCH | bool01 | - | Basic | Safe | R | Run without questions | Runs the whole check without asking anything, which is needed to run it over a remote connection. |
| b.http_port | HTTP_PORT | int 1..65535 | - | Expert | Safe | R | Port for plain web pages | The port used for the plain web page test. |
| b.https_port | HTTPS_PORT | int 1..65535 | - | Expert | Safe | R | Port for secure sites | The port used for the secure website test. |
| b.quic_port | QUIC_PORT | int 1..65535 | - | Expert | Safe | R | Port for QUIC | The port used for the QUIC test. |
| b.skip_dnscheck | SKIP_DNSCHECK | bool01 | - | Advanced | Safe | R | Skip the name lookup check | Does not check whether your provider lies in name lookups. |
| b.skip_ipblock | SKIP_IPBLOCK | bool01 | - | Advanced | Safe | R | Skip the address block check | Does not check whether the address or port is blocked outright. |
| b.pktws_extra_post | PKTWS_EXTRA_POST | raw | - | Expert | Careful | R | Extra engine option after | One more engine option added after the strategy being tested, written without spaces. |
| b.pktws_extra_pre | PKTWS_EXTRA_PRE | raw | - | Expert | Careful | R | Extra engine option before | One more engine option added before the strategy being tested, written without spaces. |
| b.dnscheck_dns | DNSCHECK_DNS | ips | - | Expert | Safe | R | Name servers for the lookup check | Other name servers used to compare answers, written separated by commas. |
| b.dnscheck_dom | DNSCHECK_DOM | domains | - | Expert | Safe | R | Sites for the lookup check | The sites used when comparing name lookup answers, separated by commas. |
| b.secure_dns | SECURE_DNS | bool01 | - | Advanced | Safe | R | Use encrypted name lookups | Forces encrypted name lookups on or off for the check. |
| b.doh_servers | DOH_SERVERS | text 400 | - | Expert | Safe | R | Encrypted name servers to try | Addresses of encrypted name servers, separated by commas, from which a working one is chosen. |
| b.doh_server | DOH_SERVER | text 200 | - | Expert | Safe | R | One encrypted name server | A single encrypted name server to use, which switches automatic choice off. |
| b.unblocked_dom | UNBLOCKED_DOM | domains | - | Expert | Safe | R | A site that always opens | A site known to open, used as a reference when checking for address blocks. |
| b.simulate | SIMULATE | bool01 | - | Expert | Safe | R | Simulation mode | Replaces real requests with random results, which is only for testing the check itself. |
| b.sim_success_rate | SIM_SUCCESS_RATE | int 0..100 | - | Expert | Safe | R | Simulation success chance | The chance in percent that a simulated request succeeds. |
| b.min_ttl | MIN_TTL | int 1..255 | - | Expert | Safe | R | Smallest lifetime to try | The lowest packet lifetime in hops the standard test tries. |
| b.max_ttl | MAX_TTL | int 0..255 | - | Expert | Safe | R | Largest lifetime to try | The highest packet lifetime in hops the standard test tries, and 0 switches these tests off. |
| b.min_autottl_delta | MIN_AUTOTTL_DELTA | int 0..255 | - | Expert | Safe | R | Smallest automatic lifetime change | The smallest negative change the automatic lifetime test tries. |
| b.max_autottl_delta | MAX_AUTOTTL_DELTA | int 0..255 | - | Expert | Safe | R | Largest automatic lifetime change | The largest negative change the automatic lifetime test tries, and 0 switches these tests off. |
| b.fake_repeats | FAKE_REPEATS | int 1..1000 | - | Expert | Safe | R | Fake packet repeats | How many times each fake packet is sent in the standard test. |
| b.foolings46_tcp | FOOLINGS46_TCP | choices tcp_md5,badsum,tcp_seq,tcp_ack,tcp_ts,tcp_flags_set,tcp_flags_unset | - | Expert | Safe | R | Disguises to try for IPv4 and IPv6 | The packet disguises the standard test tries for both internet versions. |
| b.foolings6_tcp | FOOLINGS6_TCP | choices tcp_md5,badsum,tcp_seq,tcp_ack,tcp_ts,tcp_flags_set,tcp_flags_unset | - | Expert | Safe | R | Disguises to try for IPv6 only | The packet disguises the standard test tries only for IPv6. |
| b.fake_http | FAKE_HTTP | path | - | Expert | Safe | R | Fake file for plain web pages | The file used as the decoy in tests of plain web pages. |
| b.fake_https | FAKE_HTTPS | path | - | Expert | Safe | R | Fake file for secure sites | The file used as the decoy in tests of secure websites. |
| b.faked_pattern_http | FAKED_PATTERN_HTTP | path | - | Expert | Safe | R | Fake split filler for plain pages | The file used to fill fake pieces in split tests of plain web pages. |
| b.faked_pattern_https | FAKED_PATTERN_HTTPS | path | - | Expert | Safe | R | Fake split filler for secure sites | The file used to fill fake pieces in split tests of secure websites. |
| b.fake_quic | FAKE_QUIC | path | - | Expert | Safe | R | Fake file for QUIC | The file used as the decoy in QUIC tests. |
| b.seqovl_pattern_http | SEQOVL_PATTERN_HTTP | path | - | Expert | Safe | R | Overlap filler for plain pages | The file used to fill the overlap in tests of plain web pages. |
| b.seqovl_pattern_https | SEQOVL_PATTERN_HTTPS | path | - | Expert | Safe | R | Overlap filler for secure sites | The file used to fill the overlap in tests of secure websites. |
| b.multidisorder | MULTIDISORDER | choice multidisorder/multidisorder_legacy | - | Expert | Safe | R | Which reverse-split version to test | Chooses between the current and the older way of cutting and reversing pieces. |
| b.hostfake | HOSTFAKE | domains | - | Expert | Safe | R | Fake site name for tests | The fake site name used in tests that hide the real name. |
| b.notest_basic_http | NOTEST_BASIC_HTTP | bool01 | - | Advanced | Safe | R | Skip basic tests (HTTP) | Leaves out the basic tests for plain web pages, which makes the check shorter. |
| b.notest_misc_http | NOTEST_MISC_HTTP | bool01 | - | Advanced | Safe | R | Skip miscellaneous tests (HTTP) | Leaves out the miscellaneous tests for plain web pages, which makes the check shorter. |
| b.notest_misc_https | NOTEST_MISC_HTTPS | bool01 | - | Advanced | Safe | R | Skip miscellaneous tests (HTTPS) | Leaves out the miscellaneous tests for secure web pages, which makes the check shorter. |
| b.notest_oob_http | NOTEST_OOB_HTTP | bool01 | - | Advanced | Safe | R | Skip urgent-byte tests (HTTP) | Leaves out the urgent-byte tests for plain web pages, which makes the check shorter. |
| b.notest_oob_https | NOTEST_OOB_HTTPS | bool01 | - | Advanced | Safe | R | Skip urgent-byte tests (HTTPS) | Leaves out the urgent-byte tests for secure web pages, which makes the check shorter. |
| b.notest_multi_http | NOTEST_MULTI_HTTP | bool01 | - | Advanced | Safe | R | Skip split tests (HTTP) | Leaves out the split tests for plain web pages, which makes the check shorter. |
| b.notest_multi_https | NOTEST_MULTI_HTTPS | bool01 | - | Advanced | Safe | R | Skip split tests (HTTPS) | Leaves out the split tests for secure web pages, which makes the check shorter. |
| b.notest_seqovl_http | NOTEST_SEQOVL_HTTP | bool01 | - | Advanced | Safe | R | Skip overlap tests (HTTP) | Leaves out the overlap tests for plain web pages, which makes the check shorter. |
| b.notest_seqovl_https | NOTEST_SEQOVL_HTTPS | bool01 | - | Advanced | Safe | R | Skip overlap tests (HTTPS) | Leaves out the overlap tests for secure web pages, which makes the check shorter. |
| b.notest_syndata_http | NOTEST_SYNDATA_HTTP | bool01 | - | Advanced | Safe | R | Skip connection-start data tests (HTTP) | Leaves out the connection-start data tests for plain web pages, which makes the check shorter. |
| b.notest_syndata_https | NOTEST_SYNDATA_HTTPS | bool01 | - | Advanced | Safe | R | Skip connection-start data tests (HTTPS) | Leaves out the connection-start data tests for secure web pages, which makes the check shorter. |
| b.notest_fake_http | NOTEST_FAKE_HTTP | bool01 | - | Advanced | Safe | R | Skip fake-packet tests (HTTP) | Leaves out the fake-packet tests for plain web pages, which makes the check shorter. |
| b.notest_fake_https | NOTEST_FAKE_HTTPS | bool01 | - | Advanced | Safe | R | Skip fake-packet tests (HTTPS) | Leaves out the fake-packet tests for secure web pages, which makes the check shorter. |
| b.notest_faked_http | NOTEST_FAKED_HTTP | bool01 | - | Advanced | Safe | R | Skip fake-split tests (HTTP) | Leaves out the fake-split tests for plain web pages, which makes the check shorter. |
| b.notest_faked_https | NOTEST_FAKED_HTTPS | bool01 | - | Advanced | Safe | R | Skip fake-split tests (HTTPS) | Leaves out the fake-split tests for secure web pages, which makes the check shorter. |
| b.notest_hostfake_http | NOTEST_HOSTFAKE_HTTP | bool01 | - | Advanced | Safe | R | Skip fake-site-name tests (HTTP) | Leaves out the fake-site-name tests for plain web pages, which makes the check shorter. |
| b.notest_hostfake_https | NOTEST_HOSTFAKE_HTTPS | bool01 | - | Advanced | Safe | R | Skip fake-site-name tests (HTTPS) | Leaves out the fake-site-name tests for secure web pages, which makes the check shorter. |
| b.notest_fake_multi_http | NOTEST_FAKE_MULTI_HTTP | bool01 | - | Advanced | Safe | R | Skip fake-plus-split tests (HTTP) | Leaves out the fake-plus-split tests for plain web pages, which makes the check shorter. |
| b.notest_fake_multi_https | NOTEST_FAKE_MULTI_HTTPS | bool01 | - | Advanced | Safe | R | Skip fake-plus-split tests (HTTPS) | Leaves out the fake-plus-split tests for secure web pages, which makes the check shorter. |
| b.notest_fake_faked_http | NOTEST_FAKE_FAKED_HTTP | bool01 | - | Advanced | Safe | R | Skip fake-plus-fake-split tests (HTTP) | Leaves out the fake-plus-fake-split tests for plain web pages, which makes the check shorter. |
| b.notest_fake_faked_https | NOTEST_FAKE_FAKED_HTTPS | bool01 | - | Advanced | Safe | R | Skip fake-plus-fake-split tests (HTTPS) | Leaves out the fake-plus-fake-split tests for secure web pages, which makes the check shorter. |
| b.notest_fake_hostfake_http | NOTEST_FAKE_HOSTFAKE_HTTP | bool01 | - | Advanced | Safe | R | Skip fake-plus-fake-name tests (HTTP) | Leaves out the fake-plus-fake-name tests for plain web pages, which makes the check shorter. |
| b.notest_fake_hostfake_https | NOTEST_FAKE_HOSTFAKE_HTTPS | bool01 | - | Advanced | Safe | R | Skip fake-plus-fake-name tests (HTTPS) | Leaves out the fake-plus-fake-name tests for secure web pages, which makes the check shorter. |
| b.notest_quic | NOTEST_QUIC | bool01 | - | Advanced | Safe | R | Skip QUIC tests | Leaves out the tests for the QUIC web protocol, which makes the check shorter. |

Relations:

- `b.curl_max_time_quic` requires `b.enable_http3`
- `b.quic_port` requires `b.enable_http3`
- `b.notest_quic` conflicts with `b.enable_http3`
- `b.sim_success_rate` requires `b.simulate`
- `b.doh_server` conflicts with `b.doh_servers`
- `b.max_ttl` requires `b.test`

Notes: `PKTWS_EXTRA_POST_1` to `PKTWS_EXTRA_POST_9` and `PKTWS_EXTRA_PRE_1` to `PKTWS_EXTRA_PRE_9` are for values with spaces and are in Appendix C. `SCANLEVEL` takes `quick`, `standard` or `force`; the sweep's "very quick" depth is sent to the router as `quick`. Whole-number settings of the standard test (`MIN_TTL` to `FAKE_REPEATS`) apply only to the standard test.

---

## Appendix C. Options that are not settings

Every option of the pinned manual is either a row of Appendix B or here. A line of `tests/fixtures/manual-options.txt` that is in neither fails the completeness test. Names are written as in the fixture.

| name | part | reason |
| ---- | ---- | ------ |
| `--version` | B.1 | Not a setting. The program shows its own version and the zapret2 version from `.version`. |
| `@config_file` | B.1 | The program writes its own file and starts the engine with `@file`; reading an existing file is the importer. |
| `--comment` | B.1 | Ignored by the engine and a comment would contain spaces; notes are not stored. |
| `--daemon`, `--chdir`, `--pidfile` | B.1 | Managed by the Windows service and by the router startup scripts. The program uses absolute paths. |
| `--user`, `--uid`, `--qnum`, `--bind-fix4`, `--bind-fix6`, `--fwmark` | B.1 | Linux service options that the router scripts add themselves (the manual says so). The packet mark is `DESYNC_MARK`. |
| `--port` | B.1 | Option of the BSD build, which this program does not support. |
| `--lua-desync` | B.8 | Written by the compiler for every method step; the methods and their arguments are the rows of B.8 to B.11. |
| `--lua-init` with Lua text | B.1 | Text with spaces and arbitrary code; only `@file` is supported. |
| `--wf-raw-part`, `--wf-raw-filter`, `--wf-raw` with filter text | B.4 | The filter text has spaces; only filter files are supported. |
| `luaexec` | B.8 | Runs Lua text given in an argument, so it carries spaces and arbitrary code. |
| `pass`, `pktdebug`, `argdebug`, `posdebug`, `detect_payload_str`, `desync_orchestrator_example` | B.8 | Developer tools for writing and debugging scripts, not for an average person. |
| `cond_lua` | B.10 | Condition given as Lua text. |
| `ifout` | B.7 | Passed on internally exactly as received; changing it breaks sending on Windows. |
| `NFQWS2_OPT` | B.12 | Generated from the profiles; not edited as text. |
| `IPSET_OPT`, `IP2NET_OPT4`, `IP2NET_OPT6` | B.12 | Their values are option lists with spaces. |
| `IFACE_LAN`, `IFACE_WAN`, `IFACE_WAN6` | B.12 | Only for classic Linux, which this program does not support. |
| `PKTWS_EXTRA_POST_1` to `PKTWS_EXTRA_POST_9`, `PKTWS_EXTRA_PRE_1` to `PKTWS_EXTRA_PRE_9` | B.13 | Meant for values with spaces. |
| `list_http.txt`, `list_https_tls12.txt`, `list_https_tls13.txt`, `list_quic.sh` | B.13 | Strategy lists of the router's custom test; editing them is not a setting. |
| `ip2net` and `mdig` parameters | B.12 | Separate helper programs of zapret2, not run by this program. |
| Lua and C interfaces (`desync`, `ctrack`, timers, dissect and reconstruct functions) | B.0 | Programming interfaces for writing scripts, not settings. |

---

## Appendix D. Presets

A preset is a short list of profiles the program adds to the configuration with one button, so a person can start from something that is known to be sensible and then change it. A preset is a starting point, not a promise: every method works on some provider networks and not on others. Each preset ends with a suggestion to run the site check.

Rules (slice 16): a preset adds profiles named as below and never removes or edits another profile; applying the same preset twice replaces its own profiles only; "Undo" restores the configuration from before the last preset. On Windows a preset also sets the capture rows listed under it, unless the person has already set them to other values (then the preset reports the clash and changes nothing).

Common to all presets: the first line of each TCP profile uses `r.out_range = -d10`; TCP profiles on 443 use `p.filter_l7 = tls` and `r.payload = tls_client_hello`; QUIC profiles use `p.filter_udp = 443`, `p.filter_l7 = quic`, `r.payload = quic_initial` and no range.

| preset id | title | plain | risk | profiles it adds | capture rows on Windows |
| --------- | ----- | ----- | ---- | ---------------- | ----------------------- |
| `standard` | Recommended starting point | A common mix of a fake packet and reversed pieces for secure websites, plus a helper for QUIC. | Careful | `easy-https`: `p.filter_tcp=443`; steps `fake` (`blob=fake_default_tls`, `tcp_md5`), `multidisorder` (`pos=1,midsld`). `easy-quic`: `fake` (`blob=fake_default_quic`, `repeats=6`). | `w.wf_tcp_out=443`, `w.wf_raw_part` = the QUIC first-packets filter file |
| `zapret2-sample` | The zapret2 sample recipe | The three-profile example that ships with zapret2: plain web pages, secure websites and QUIC. | Careful | `sample-http`: `p.filter_tcp=80`, `p.filter_l7=http`, `r.payload=http_req`; steps `fake` (`blob=fake_default_http`, `tcp_md5`), `multisplit` (`pos=method+2`). `sample-https`: `p.filter_tcp=443`; steps `fake` (`blob=fake_default_tls`, `tcp_md5`, `tcp_seq=-10000`), `multidisorder` (`pos=1,midsld`). `sample-quic`: `fake` (`blob=fake_default_quic`, `repeats=6`). | `w.wf_tcp_out=80,443`, QUIC filter file |
| `cut-only` | Only cut the request | Cuts the first request of a secure site in two and sends no fake packets, which is gentle on most sites. | Careful | `cut-https`: `p.filter_tcp=443`; step `multisplit` (`pos=2`). | `w.wf_tcp_out=443` |
| `fake-only` | Only send a fake packet | Sends a decoy before the real first request of a secure site and cuts nothing. | Careful | `fake-https`: `p.filter_tcp=443`; step `fake` (`blob=fake_default_tls`, `tcp_md5`). | `w.wf_tcp_out=443` |
| `quic-only` | Help QUIC sites only | Adds only the helper for the QUIC web protocol and leaves other traffic alone. | Careful | `easy-quic` as in `standard`. | QUIC filter file |
| `web-tricks` | Tricks for plain web pages | Changes the letter case of the Host word in plain web requests, which some filters do not expect. | Careful | `tricks-http`: `p.filter_tcp=80`, `p.filter_l7=http`, `r.payload=http_req`; step `http_hostcase`. | `w.wf_tcp_out=80` |

The router version of a preset writes the same profiles into `NFQWS2_OPT` (slice 15) and sets `o.nfqws2_enable=1` and the ports of the profiles; it does not change `o.mode_filter`.

---
