//! Command generators. Every function is pure: it takes settings and returns the script text.
//! Instruction source: https://denpiligrim.ru/guides/zapret2 and the official bol-van repositories.

use crate::model::validate::{check_install_dir, ErrorCode};
use crate::settings::AppSettings;

pub const SERVICE: &str = "winws2";

/// Escapes a string for PowerShell single quotes.
pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// The install folder rule of section 8, checked before a script that uses the folder is generated.
fn checked_dir(s: &AppSettings) -> Result<(), ErrorCode> {
    check_install_dir(&s.install_dir)
}

fn dir(s: &AppSettings) -> String {
    s.install_dir
        .trim()
        .trim_end_matches(['\\', '/'])
        .to_string()
}

/// The folder with winws2.exe and the WinDivert driver inside the zapret2 release.
pub fn winws_dir(s: &AppSettings) -> String {
    format!(r"{}\binaries\windows-x86_64", dir(s))
}
pub fn winws_exe(s: &AppSettings) -> String {
    format!(r"{}\winws2.exe", winws_dir(s))
}
pub fn conf_path(s: &AppSettings) -> String {
    format!(r"{}\guide.conf", dir(s))
}
pub fn hosts_path(s: &AppSettings) -> String {
    format!(r"{}\guide-hosts.txt", dir(s))
}
pub fn extra_hosts_path(s: &AppSettings, i: usize) -> String {
    format!(r"{}\guide-hosts-extra{}.txt", dir(s), i + 1)
}
fn lua_path(s: &AppSettings, name: &str) -> String {
    format!(r"{}\lua\{}", dir(s), name)
}
/// A partial WinDivert filter: only the first QUIC packets, not all of UDP 443.
pub fn quic_filter_path(s: &AppSettings) -> String {
    format!(
        r"{}\init.d\windivert.filter.examples\windivert_part.quic_initial_ietf.txt",
        dir(s)
    )
}

const PS_HEAD: &str = "$ErrorActionPreference = 'Stop'\n\
$ProgressPreference = 'SilentlyContinue'\n\
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\n\
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12\n";

fn script(body: &str) -> String {
    format!("{PS_HEAD}{body}")
}

// ---------------------------------------------------------------- Windows

/// One line of `sha256sum.txt`: a 64-digit hash, spaces, an optional `*`, the path with the archive folder.
const SUM_LINE: &str = r"^([0-9a-fA-F]{64})\s+\*?(.+)$";
/// The archive folder at the start of a path in `sha256sum.txt`.
const SUM_PREFIX: &str = r"^[^/\\]+[/\\]";

/// The files that must be in the release before anything is copied.
const NEEDED: [&str; 6] = [
    r"binaries\windows-x86_64\winws2.exe",
    r"binaries\windows-x86_64\WinDivert64.sys",
    r"binaries\windows-x86_64\WinDivert.dll",
    r"binaries\windows-x86_64\cygwin1.dll",
    r"lua\zapret-lib.lua",
    r"lua\zapret-antidpi.lua",
];

/// Reads the latest tag from the GitHub API, else from the redirect of `releases/latest`.
/// A tag that does not look like a version is dropped, so it can never reach a URL.
const TAG_FN: &str = r#"function Get-LatestTag {
  $tag = $null
  try {
    $r = Invoke-RestMethod -Headers @{ 'User-Agent' = 'zapret2-easy' } -Uri 'https://api.github.com/repos/bol-van/zapret2/releases/latest'
    $tag = $r.tag_name
  } catch { }
  if (-not $tag) {
    try {
      $req = [Net.HttpWebRequest]::Create('https://github.com/bol-van/zapret2/releases/latest')
      $req.AllowAutoRedirect = $false
      $req.UserAgent = 'zapret2-easy'
      $resp = $req.GetResponse()
      $loc = $resp.Headers['Location']
      $resp.Close()
      $tag = ($loc -split '/')[-1]
    } catch { }
  }
  if ($tag -notmatch '^v?\d[0-9A-Za-z._-]*$') { return $null }
  return $tag
}
$tag = Get-LatestTag
if (-not $tag) { throw 'Could not determine the latest zapret2 version. Nothing was installed' }
"#;

/// Downloads nothing itself: compares every listed file that exists in the unpacked archive and
/// stops when one differs or when no file could be compared. Then checks the files the engine needs.
const VERIFY: &str = r#"  Write-Host 'Verifying checksums'
  $bad = 0
  $n = 0
  foreach ($line in Get-Content (Join-Path $tmp 'sha256sum.txt')) {
    if ($line -notmatch '__SUM_LINE__') { continue }
    $hash = $Matches[1].ToLower()
    $rel = ($Matches[2].Trim()) -replace '__SUM_PREFIX__', ''
    $p = Join-Path $src $rel
    if (Test-Path -LiteralPath $p -PathType Leaf) {
      $n++
      if ((Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLower() -ne $hash) { Write-Host "  mismatch  $rel"; $bad++ }
    }
  }
  Write-Host "Files verified: $n"
  if ($n -eq 0) { throw 'Could not verify the checksums' }
  if ($bad -gt 0) { throw "Checksums do not match: $bad" }
  $need = @(__NEEDED__)
  foreach ($f in $need) { if (-not (Test-Path (Join-Path $src $f))) { throw "Not found: $f" } }
"#;

fn verify_block() -> String {
    let needed = NEEDED
        .iter()
        .map(|f| ps_quote(f))
        .collect::<Vec<_>>()
        .join(", ");
    VERIFY
        .replace("__SUM_LINE__", SUM_LINE)
        .replace("__SUM_PREFIX__", SUM_PREFIX)
        .replace("__NEEDED__", &needed)
}

const DL_BODY: &str = r#"$dir = __DIR__
if (-not [Environment]::Is64BitOperatingSystem) { throw 'zapret2 needs a 64-bit Windows 10 or 11. Nothing was installed' }
__TAG_FN__Write-Host "Downloading zapret2 $tag"
$tmp = Join-Path $env:TEMP ('zapret2-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
  $base = "https://github.com/bol-van/zapret2/releases/download/$tag"
  $zip = Join-Path $tmp 'release.zip'
  Invoke-WebRequest -UseBasicParsing -Uri "$base/zapret2-$tag.zip" -OutFile $zip
  Invoke-WebRequest -UseBasicParsing -Uri "$base/sha256sum.txt" -OutFile (Join-Path $tmp 'sha256sum.txt')
  Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'x') -Force
  $src = (Get-ChildItem (Join-Path $tmp 'x') -Directory | Select-Object -First 1).FullName
__VERIFY__  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  Copy-Item -Path (Join-Path $src '*') -Destination $dir -Recurse -Force
  Set-Content -Path (Join-Path $dir '.version') -Value $tag -Encoding ASCII
} finally {
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "Done. zapret2 $tag installed in $dir"
"#;

pub fn download(s: &AppSettings) -> Result<String, ErrorCode> {
    checked_dir(s)?;
    Ok(script(
        &DL_BODY
            .replace("__TAG_FN__", TAG_FN)
            .replace("__VERIFY__", &verify_block())
            .replace("__DIR__", &ps_quote(&dir(s))),
    ))
}

/// Splits an argument string into separate arguments (quotes are honoured).
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn has_opt(args: &[String], name: &str) -> bool {
    args.iter()
        .any(|a| a == name || a.starts_with(&format!("{name}=")))
}

/// Adds IPv6 counterparts of TTL parameters: zapret2 does not apply them to IPv6 on its own.
pub fn augment_ipv6(args: &str) -> String {
    split_args(args)
        .into_iter()
        .map(|tok| {
            if !tok.starts_with("--lua-desync=") {
                return tok;
            }
            let parts: Vec<String> = tok.split(':').map(str::to_string).collect();
            let mut out = parts.clone();
            for p in &parts {
                if let Some(v) = p.strip_prefix("ip_ttl=") {
                    if !parts.iter().any(|x| x.starts_with("ip6_ttl=")) {
                        out.push(format!("ip6_ttl={v}"));
                    }
                } else if let Some(v) = p.strip_prefix("ip_autottl=") {
                    if !parts.iter().any(|x| x.starts_with("ip6_autottl=")) {
                        out.push(format!("ip6_autottl={v}"));
                    }
                }
            }
            out.join(":")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn needs_empty(args: &str) -> bool {
    args.contains("--payload=empty")
}

fn needs_default_payload(args: &[String]) -> bool {
    let joined = args.join(" ");
    !has_opt(args, "--payload") && !joined.contains("syndata") && !joined.contains("oob")
}

/// One TCP profile for HTTPS. `--out-range=-d10` stops Lua after the first 10 data packets.
pub fn tcp_profile(args: &str, hostlist: Option<&str>, ipv6: bool) -> Vec<String> {
    let a = split_args(&if ipv6 {
        augment_ipv6(args)
    } else {
        args.to_string()
    });
    let mut l: Vec<String> = vec!["--filter-tcp=443".into(), "--filter-l7=tls".into()];
    if let Some(h) = hostlist {
        l.push(format!("--hostlist={h}"));
    }
    l.push("--out-range=-d10".into());
    if needs_default_payload(&a) {
        l.push("--payload=tls_client_hello".into());
    }
    l.extend(a);
    l
}

/// One UDP profile for QUIC.
pub fn udp_profile(args: &str, hostlist: Option<&str>, ipv6: bool) -> Vec<String> {
    let a = split_args(&if ipv6 {
        augment_ipv6(args)
    } else {
        args.to_string()
    });
    let mut l: Vec<String> = vec!["--filter-udp=443".into(), "--filter-l7=quic".into()];
    if let Some(h) = hostlist {
        l.push(format!("--hostlist={h}"));
    }
    if !has_opt(&a, "--payload") {
        l.push("--payload=quic_initial".into());
    }
    l.extend(a);
    l
}

fn conf_header(s: &AppSettings, tcp: bool, quic: bool, empty: bool, sweep: bool) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    if sweep {
        l.push("--wf-priority=2000".into());
    }
    if !s.ipv6 || sweep {
        l.push("--wf-l3=ipv4".into());
    }
    if tcp {
        l.push("--wf-tcp-out=443".into());
    }
    if empty {
        l.push("--wf-tcp-empty=1".into());
    }
    if quic {
        l.push(format!("--wf-raw-part=@{}", quic_filter_path(s)));
    }
    l.push(format!("--lua-init=@{}", lua_path(s, "zapret-lib.lua")));
    l.push(format!("--lua-init=@{}", lua_path(s, "zapret-antidpi.lua")));
    l
}

fn join_conf(lines: Vec<String>) -> String {
    let mut c = lines.join("\r\n");
    c.push_str("\r\n");
    c
}

/// A configuration for one strategy during the sweep (no domain lists).
pub fn sweep_conf(s: &AppSettings, args: &str, quic: bool) -> String {
    let mut l = conf_header(s, !quic, quic, needs_empty(args), true);
    l.extend(if quic {
        udp_profile(args, None, true)
    } else {
        tcp_profile(args, None, true)
    });
    join_conf(l)
}

pub struct Conf {
    pub conf: String,
    /// Extra domain list files: (path, content).
    pub files: Vec<(String, String)>,
}

/// The final guide.conf: single-domain profiles first, then the main one, then QUIC.
pub fn build_conf(s: &AppSettings) -> Option<Conf> {
    let tls = !s.legacy().tls_strategy.trim().is_empty();
    let quic = !s.legacy().quic_strategy.trim().is_empty();
    let extras: Vec<_> = s
        .legacy()
        .tls_extra
        .iter()
        .filter(|e| !e.args.trim().is_empty())
        .collect();
    if !tls && !quic && extras.is_empty() {
        return None;
    }
    let all = format!(
        "{} {} {}",
        s.legacy().tls_strategy,
        s.legacy().quic_strategy,
        extras
            .iter()
            .map(|e| e.args.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut l = conf_header(s, tls || !extras.is_empty(), quic, needs_empty(&all), false);
    let mut files: Vec<(String, String)> = Vec::new();
    let mut profiles: Vec<Vec<String>> = Vec::new();

    for (i, e) in extras.iter().enumerate() {
        let path = extra_hosts_path(s, i);
        let (list, _) = crate::domains::clean(&e.hosts, 1000);
        files.push((path.clone(), format!("{}\r\n", list.replace('\n', "\r\n"))));
        profiles.push(tcp_profile(&e.args, Some(&path), s.ipv6));
    }
    let hostlist = s.legacy().use_hostlist && !s.legacy().hosts.trim().is_empty();
    if hostlist {
        let (list, _) = crate::domains::clean(&s.legacy().hosts, 1000);
        files.push((hosts_path(s), format!("{}\r\n", list.replace('\n', "\r\n"))));
    }
    let hp = if hostlist { Some(hosts_path(s)) } else { None };
    if tls {
        profiles.push(tcp_profile(&s.legacy().tls_strategy, hp.as_deref(), s.ipv6));
    }
    if quic {
        profiles.push(udp_profile(
            &s.legacy().quic_strategy,
            hp.as_deref(),
            s.ipv6,
        ));
    }
    for (i, p) in profiles.into_iter().enumerate() {
        if i > 0 {
            l.push("--new".into());
        }
        l.extend(p);
    }
    Some(Conf {
        conf: join_conf(l),
        files,
    })
}

pub fn service_install(s: &AppSettings) -> Result<String, ErrorCode> {
    checked_dir(s)?;
    Ok(script(&format!(
        r#"$exe = {exe}
$conf = {conf}
if (-not (Test-Path $conf)) {{ throw "No guide.conf. Save the configuration first." }}
if (Get-Service -Name '{svc}' -ErrorAction SilentlyContinue) {{
  Write-Host "Service {svc} already exists, recreating"
  Stop-Service -Name '{svc}' -Force -ErrorAction SilentlyContinue
  sc.exe delete '{svc}' | Out-Null
  Start-Sleep -Seconds 1
}}
$bin = '"' + $exe + '" @"' + $conf + '"'
New-Service -Name '{svc}' -BinaryPathName $bin -DisplayName 'zapret2 DPI bypass' -StartupType Automatic | Out-Null
sc.exe description '{svc}' 'zapret2 DPI bypass software' | Out-Null
Start-Service -Name '{svc}'
Get-Service -Name '{svc}' | Format-Table Name, Status, StartType -AutoSize | Out-String | Write-Host
Write-Host "Service installed and started"
"#,
        exe = ps_quote(&winws_exe(s)),
        conf = ps_quote(&conf_path(s)),
        svc = SERVICE,
    )))
}

/// Which service buttons are enabled for a state reported by `probe`:
/// `Running`, `Stopped`, other states of an existing service, or `None` when there is no service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceActions {
    pub start: bool,
    pub stop: bool,
    pub autostart_on: bool,
    pub autostart_off: bool,
}

pub fn service_actions(status: &str) -> ServiceActions {
    let exists = !matches!(status, "" | "None");
    ServiceActions {
        start: status == "Stopped",
        stop: status == "Running",
        autostart_on: exists,
        autostart_off: exists,
    }
}

pub fn service_start() -> String {
    script(&format!(
        "Start-Service -Name '{SERVICE}'\nWrite-Host 'Service started'\n"
    ))
}

pub fn service_stop() -> String {
    script(&format!(
        "Stop-Service -Name '{SERVICE}' -Force\nWrite-Host 'Service stopped. Autostart is kept'\n"
    ))
}

pub fn service_autostart(enabled: bool) -> String {
    let mode = if enabled { "Automatic" } else { "Manual" };
    script(&format!(
        "Set-Service -Name '{SERVICE}' -StartupType {mode}\nWrite-Host 'Startup type: {mode}'\n"
    ))
}

const UP_BODY: &str = r#"$dir = __DIR__
if (-not (Test-Path (Join-Path $dir 'binaries\windows-x86_64\winws2.exe'))) { throw 'Zapret 2 is not installed yet' }
__TAG_FN__$verFile = Join-Path $dir '.version'
$cur = if (Test-Path $verFile) { (Get-Content $verFile -Raw).Trim() } else { '' }
if ($tag -eq $cur) {
  Write-Host "Already up to date, no update needed ($tag)"
  return
}
Write-Host "New version found: $cur -> $tag"
$tmp = Join-Path $env:TEMP ('zapret2-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
  $base = "https://github.com/bol-van/zapret2/releases/download/$tag"
  $zip = Join-Path $tmp 'release.zip'
  Invoke-WebRequest -UseBasicParsing -Uri "$base/zapret2-$tag.zip" -OutFile $zip
  Invoke-WebRequest -UseBasicParsing -Uri "$base/sha256sum.txt" -OutFile (Join-Path $tmp 'sha256sum.txt')
  Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'x') -Force
  $src = (Get-ChildItem (Join-Path $tmp 'x') -Directory | Select-Object -First 1).FullName
__VERIFY__  $svc = Get-Service -Name 'winws2' -ErrorAction SilentlyContinue
  $wasRunning = $svc -and $svc.Status -eq 'Running'
  if ($wasRunning) { Stop-Service -Name 'winws2' -Force }
  Get-Process winws2 -ErrorAction SilentlyContinue | Stop-Process -Force
  $bak = Join-Path $dir ('backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
  New-Item -ItemType Directory -Force -Path $bak | Out-Null
  foreach ($d in @('binaries\windows-x86_64', 'lua', 'files')) {
    $from = Join-Path $dir $d
    if (Test-Path $from) { Copy-Item -Path $from -Destination (Join-Path $bak $d) -Recurse -Force }
  }
  Write-Host "Backup: $bak"
  Copy-Item -Path (Join-Path $src '*') -Destination $dir -Recurse -Force
  Set-Content -Path $verFile -Value $tag -Encoding ASCII
  if ($wasRunning) { Start-Service -Name 'winws2'; Write-Host 'Service started again' }
  Write-Host "Update finished. guide.conf and the domain list were kept"
} finally {
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
"#;

pub fn update(s: &AppSettings) -> Result<String, ErrorCode> {
    checked_dir(s)?;
    Ok(script(
        &UP_BODY
            .replace("__TAG_FN__", TAG_FN)
            .replace("__VERIFY__", &verify_block())
            .replace("__DIR__", &ps_quote(&dir(s))),
    ))
}

pub fn uninstall(s: &AppSettings) -> Result<String, ErrorCode> {
    checked_dir(s)?;
    let mut b = format!(
        r#"if (Get-Service -Name '{svc}' -ErrorAction SilentlyContinue) {{
  Stop-Service -Name '{svc}' -Force -ErrorAction SilentlyContinue
  sc.exe delete '{svc}' | Out-Null
  if (Get-Service -Name '{svc}' -ErrorAction SilentlyContinue) {{ Write-Host "Error: could not remove the service. Restart Windows and retry" }}
  else {{ Write-Host "Service {svc} removed" }}
}} else {{ Write-Host "Service {svc} missing" }}
Get-Process winws2 -ErrorAction SilentlyContinue | Stop-Process -Force
"#,
        svc = SERVICE
    );
    if s.remove_windivert {
        b.push_str(
            "foreach ($n in @('WinDivert', 'WinDivert14')) { sc.exe stop $n 2>&1 | Out-Null; sc.exe delete $n 2>&1 | Out-Null }\nWrite-Host 'Driver WinDivert removed'\n",
        );
    }
    if s.remove_files {
        b.push_str(&format!(
            "Remove-Item -Path {} -Recurse -Force -ErrorAction Stop\nWrite-Host 'Install folder removed'\n",
            ps_quote(&dir(s))
        ));
    }
    b.push_str("Write-Host 'Done'\n");
    Ok(script(&b))
}

pub fn probe(s: &AppSettings) -> Result<String, ErrorCode> {
    checked_dir(s)?;
    Ok(script(&format!(
        r#"$e = Test-Path {exe}
$c = Test-Path {conf}
$svc = Get-Service -Name '{svc}' -ErrorAction SilentlyContinue
$st = if ($svc) {{ $svc.Status.ToString() }} else {{ 'None' }}
$vf = Join-Path {dir} '.version'
$v = if (Test-Path $vf) {{ (Get-Content $vf -Raw).Trim() }} else {{ '' }}
Write-Output "installed=$e;conf=$c;service=$st;version=$v"
"#,
        exe = ps_quote(&winws_exe(s)),
        conf = ps_quote(&conf_path(s)),
        dir = ps_quote(&dir(s)),
        svc = SERVICE,
    )))
}

// ---------------------------------------------------------------- newer scripts

pub const REPO: &str = "FlexEbat/zapret2-easy";

/// The most sites one check run tests.
pub const MAX_CHECK: usize = 16;

/// Checks site availability with curl.exe (present in Windows 10 and 11).
pub fn site_check(domains: &[String]) -> String {
    let list = domains
        .iter()
        .take(MAX_CHECK)
        .map(|d| ps_quote(d))
        .collect::<Vec<_>>()
        .join(", ");
    script(
        &r#"$domains = @(__LIST__)
foreach ($d in $domains) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $code = & curl.exe -s -o NUL --connect-timeout 5 -m 10 -w '%{http_code}' ("https://" + $d + "/") 2>$null
  $exit = $LASTEXITCODE
  $sw.Stop()
  $ok = if ($exit -eq 0) { 1 } else { 0 }
  Write-Host ("CHECK|{0}|{1}|{2}|{3}" -f $d, $ok, $sw.ElapsedMilliseconds, $code)
}
"#
        .replace("__LIST__", &list),
    )
}

/// The application log as it goes into the report: a line that looks like it holds a secret
/// (a token, a password, a private key or a long random string) is replaced by a marker.
pub fn report_log(lines: &[String]) -> String {
    lines
        .iter()
        .map(|l| {
            if looks_secret(l) {
                "[line removed: it may hold a secret]"
            } else {
                l.as_str()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn looks_secret(line: &str) -> bool {
    let low = line.to_lowercase();
    const WORDS: [&str; 12] = [
        "password",
        "passwd",
        "passphrase",
        "secret",
        "token",
        "api_key",
        "api-key",
        "apikey",
        "authorization",
        "private key",
        "github_pat_",
        "ghp_",
    ];
    if WORDS.iter().any(|w| low.contains(w))
        || low.contains("ssh-rsa")
        || low.contains("ssh-ed25519")
        || low.contains("begin openssh")
    {
        return true;
    }
    // A long unbroken run of letters and digits with both kinds: a key or a token. Paths and
    // addresses are cut at `/` and `.`, so they do not count.
    line.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '=' | '_' | '-')))
        .any(|w| {
            w.len() >= 32
                && w.bytes().any(|b| b.is_ascii_digit())
                && w.bytes().any(|b| b.is_ascii_alphabetic())
        })
}

/// Collects diagnostics into a file in Documents. The application log is read from `log_file`.
pub fn diagnostics(s: &AppSettings, log_file: &str) -> String {
    script(
        &r#"$out = Join-Path ([Environment]::GetFolderPath('MyDocuments')) ('zapret2-easy-diagnostics-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.txt')
$sb = New-Object System.Text.StringBuilder
function Add([string]$t) { [void]$sb.AppendLine($t) }
function Section([string]$t) { Add ''; Add ('== ' + $t) }
Add 'zapret2-easy __VER__ (settings schema __SCHEMA__)'
Add (Get-Date -Format 's')
Section 'Windows'
$os = Get-CimInstance Win32_OperatingSystem
Add ($os.Caption + ' ' + $os.Version + ' build ' + $os.BuildNumber + ' ' + $os.OSArchitecture)
$adm = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
Add ('Administrator: ' + $adm)
Section 'Service winws2'
Add ((sc.exe query winws2 2>&1) -join "`n")
Add ((sc.exe qc winws2 2>&1) -join "`n")
Section 'Driver WinDivert'
Add ((sc.exe query windivert 2>&1) -join "`n")
Section 'Processes'
Add ((Get-Process winws2 -ErrorAction SilentlyContinue | Format-Table Id, ProcessName, StartTime -AutoSize | Out-String).Trim())
Section 'Files'
$exe = __EXE__
if (Test-Path $exe) { Add ('winws2.exe sha256 ' + (Get-FileHash $exe).Hash) } else { Add 'winws2.exe not found' }
Section 'guide.conf'
if (Test-Path __CONF__) { Add (Get-Content __CONF__ -Raw) } else { Add 'not found' }
Section 'guide-hosts.txt (count)'
if (Test-Path __HOSTS__) { Add ((Get-Content __HOSTS__ | Where-Object { $_.Trim() } | Measure-Object).Count.ToString()) } else { Add 'not found' }
Section 'Application log'
if (Test-Path __LOG__) { Add (Get-Content __LOG__ -Raw -Encoding UTF8) }
Set-Content -Path $out -Value $sb.ToString() -Encoding UTF8
Write-Host ('DIAG|' + $out)
"#
        .replace("__VER__", env!("CARGO_PKG_VERSION"))
        .replace("__SCHEMA__", &crate::model::storage::SCHEMA.to_string())
        .replace("__EXE__", &ps_quote(&winws_exe(s)))
        .replace("__CONF__", &ps_quote(&conf_path(s)))
        .replace("__HOSTS__", &ps_quote(&hosts_path(s)))
        .replace("__LOG__", &ps_quote(log_file)),
    )
}

/// Asks GitHub for the latest release of the program.
pub fn self_check() -> String {
    script(
        &r#"try {
  $r = Invoke-RestMethod -UseBasicParsing -Headers @{ 'User-Agent' = 'zapret2-easy' } -Uri 'https://api.github.com/repos/__REPO__/releases/latest'
  $a = $r.assets | Where-Object { $_.name -eq 'zapret2-easy.exe' } | Select-Object -First 1
  $url = if ($a) { $a.browser_download_url } else { '' }
  $s = $r.assets | Where-Object { $_.name -eq 'SHA256SUMS' } | Select-Object -First 1
  $sums = if ($s) { $s.browser_download_url } else { '' }
  Write-Host ('LATEST|' + $r.tag_name + '|' + $url + '|' + $sums)
} catch {
  Write-Host 'LATEST|none|'
}
"#
        .replace("__REPO__", REPO),
    )
}

/// Where every update file must come from: the releases of the program's own repository.
pub fn release_prefix() -> String {
    format!("https://github.com/{REPO}/releases/download/")
}

/// Compares two version tags by their numeric parts: `v0.10.0` is newer than `v0.9.0`, and
/// `0.3` equals `0.3.0`. A part without digits counts as 0.
pub fn version_newer(tag: &str, current: &str) -> bool {
    let parts = |s: &str| -> Vec<u64> {
        let mut v: Vec<u64> = s
            .trim()
            .trim_start_matches(['v', 'V'])
            .split('.')
            .map(|p| {
                p.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect();
        while v.last() == Some(&0) {
            v.pop();
        }
        v
    };
    parts(tag) > parts(current)
}

/// Downloads the new version and its `SHA256SUMS` from the program's own release, checks size and
/// hash, and only then arranges the replacement after this process exits. On any refusal the
/// downloaded files are removed and the program is not restarted. Both addresses must be release
/// downloads of this program's repository.
pub fn self_update(
    exe_url: &str,
    sums_url: &str,
    exe: &str,
    pid: u32,
) -> Result<String, ErrorCode> {
    let prefix = release_prefix();
    for url in [exe_url, sums_url] {
        if !url.starts_with(&prefix)
            || url
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || c == '\'' || c == '`' || c == '"')
        {
            return Err(ErrorCode::BadAddress);
        }
    }
    let new = format!("{exe}.new");
    let sums = format!("{exe}.SHA256SUMS");
    let helper = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1; Move-Item -Force -LiteralPath {new} -Destination {exe}; Start-Process -FilePath {exe}",
        new = ps_quote(&new),
        exe = ps_quote(exe),
    );
    Ok(script(
        &r#"$new = __NEW__
$sums = __SUMS__
try {
  Write-Host 'Downloading the new version'
  Invoke-WebRequest -UseBasicParsing -Uri __URL__ -OutFile $new
  Invoke-WebRequest -UseBasicParsing -Uri __SUMS_URL__ -OutFile $sums
  if ((Get-Item $new).Length -lt __MIN__) { throw 'The update file is corrupted' }
  $want = $null
  foreach ($line in Get-Content $sums) {
    if ($line -match '__SUM_LINE__') {
      if ([IO.Path]::GetFileName($Matches[2].Trim()) -eq 'zapret2-easy.exe') { $want = $Matches[1].ToLower() }
    }
  }
  if (-not $want) { throw 'The checksum of the update is missing' }
  if ((Get-FileHash -LiteralPath $new -Algorithm SHA256).Hash.ToLower() -ne $want) { throw 'The update checksum does not match' }
} catch {
  Remove-Item -LiteralPath $new, $sums -Force -ErrorAction SilentlyContinue
  throw
}
Remove-Item -LiteralPath $sums -Force -ErrorAction SilentlyContinue
Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', __HELPER__
Write-Host 'RESTART'
"#
        .replace("__NEW__", &ps_quote(&new))
        .replace("__SUMS__", &ps_quote(&sums))
        .replace("__URL__", &ps_quote(exe_url))
        .replace("__SUMS_URL__", &ps_quote(sums_url))
        .replace("__MIN__", &MIN_UPDATE_BYTES.to_string())
        .replace("__SUM_LINE__", SUM_LINE)
        .replace("__HELPER__", &ps_quote(&helper)),
    ))
}

/// An update file smaller than this is refused.
pub const MIN_UPDATE_BYTES: u64 = 100_000;

/// Downloads a text list of domains from a link.
pub fn import_url(url: &str) -> String {
    script(
        &r#"$c = (Invoke-WebRequest -UseBasicParsing -Uri __URL__).Content
foreach ($l in ($c -split "`n")) { Write-Host ('LIST|' + $l.Trim()) }
"#
        .replace("__URL__", &ps_quote(url)),
    )
}

/// ssh.exe arguments for a non-interactive script run on the router.
pub fn ssh_args(s: &AppSettings) -> Vec<String> {
    [
        "-p",
        s.ow_port.trim(),
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=accept-new",
        "-o",
        "ConnectTimeout=10",
        &format!("root@{}", s.ow_host.trim()),
        "sh",
        "-s",
    ]
    .iter()
    .map(|x| x.to_string())
    .collect()
}

pub fn ow_check() -> String {
    "echo \"host: $(uname -n)\"\ncat /etc/openwrt_release 2>/dev/null\n[ -d /opt/zapret2 ] && echo 'zapret2: installed' || echo 'zapret2: not installed'\n".into()
}

// ---------------------------------------------------------------- OpenWrt

fn ow_dir(s: &AppSettings) -> String {
    format!("/tmp/zapret2-{}", s.ow_version.trim())
}
fn ow_url(s: &AppSettings) -> String {
    let v = s.ow_version.trim();
    format!("https://github.com/bol-van/zapret2/releases/download/{v}/zapret2-{v}-openwrt-embedded.tar.gz")
}

pub fn ow_ssh(s: &AppSettings) -> String {
    format!("ssh -p {} root@{}", s.ow_port.trim(), s.ow_host.trim())
}

pub fn ow_download(s: &AppSettings) -> String {
    format!(
        "(opkg update && opkg install curl ca-bundle) >/dev/null 2>&1 || apk add curl ca-bundle\n\
cd /tmp && curl -fL -o zapret2.tar.gz {url} && tar -xzf zapret2.tar.gz\n\
ls {dir}\n",
        url = ow_url(s),
        dir = ow_dir(s)
    )
}

pub fn ow_blockcheck(s: &AppSettings) -> String {
    let list = crate::domains::sample(&s.domains, 5);
    let domains = if list.is_empty() {
        "rutracker.org".to_string()
    } else {
        list.join(" ")
    };
    format!(
        "cd {dir}\nBATCH=1 DOMAINS=\"{domains}\" IPVS=\"{ipvs}\" ENABLE_HTTP=0 ENABLE_HTTPS_TLS12=1 ENABLE_HTTP3={quic} SCANLEVEL={level} sh blockcheck2.sh\n",
        dir = ow_dir(s),
        ipvs = if s.ipv6 { "4 6" } else { "4" },
        quic = u8::from(s.test_http3),
        level = s.scan_key(),
    )
}

pub fn ow_install(s: &AppSettings) -> String {
    let ipset = "/opt/zapret2/ipset";
    let extras: Vec<_> = s
        .legacy()
        .tls_extra
        .iter()
        .filter(|e| !e.args.trim().is_empty())
        .collect();
    let hostlist = s.legacy().use_hostlist && !s.legacy().hosts.trim().is_empty();
    let mut profiles: Vec<String> = Vec::new();
    let mut files = String::new();
    for (i, e) in extras.iter().enumerate() {
        let path = format!("{ipset}/zapret-hosts-extra{}.txt", i + 1);
        let (list, _) = crate::domains::clean(&e.hosts, 1000);
        files.push_str(&format!(
            "cat > ipset/zapret-hosts-extra{}.txt <<'EOF'\n{list}\nEOF\n",
            i + 1
        ));
        profiles.push(tcp_profile(&e.args, Some(&path), s.ipv6).join(" "));
    }
    let hp = format!("{ipset}/zapret-hosts-user.txt");
    if hostlist {
        let (list, _) = crate::domains::clean(&s.legacy().hosts, 1000);
        files.push_str(&format!(
            "cat > ipset/zapret-hosts-user.txt <<'EOF'\n{list}\nEOF\n"
        ));
    }
    if !s.legacy().tls_strategy.trim().is_empty() {
        profiles.push(
            tcp_profile(
                &s.legacy().tls_strategy,
                if hostlist { Some(hp.as_str()) } else { None },
                s.ipv6,
            )
            .join(" "),
        );
    }
    if !s.legacy().quic_strategy.trim().is_empty() {
        profiles.push(
            udp_profile(
                &s.legacy().quic_strategy,
                if hostlist { Some(hp.as_str()) } else { None },
                s.ipv6,
            )
            .join(" "),
        );
    }
    let opt = profiles.join("\n--new\n");
    format!(
        "cd {dir}\ncp -n config.default config\n{files}cat >> config <<'EOF'\nNFQWS2_ENABLE=1\nNFQWS2_PORTS_TCP=443\nNFQWS2_PORTS_UDP=443\nOPENWRT_LAN=\"{lan}\"\nMODE_FILTER=none\nNFQWS2_OPT=\"\n{opt}\n\"\nEOF\nsh install_easy.sh\n",
        dir = ow_dir(s),
        lan = s.ow_lan.trim(),
    )
}

pub fn ow_service(action: &str) -> String {
    format!("/etc/init.d/zapret2 {action}\n")
}

pub fn ow_update(s: &AppSettings) -> String {
    let dir = ow_dir(s);
    format!(
        "B=/root/zapret2-backup-$(date +%Y%m%d-%H%M%S)\nmkdir -p $B && cp -a /opt/zapret2/config /opt/zapret2/ipset $B/\n\
cd /tmp && curl -fL -o zapret2.tar.gz {url} && tar -xzf zapret2.tar.gz\n\
cp -a /opt/zapret2/config {dir}/config\ncp -a /opt/zapret2/ipset/zapret-hosts-user*.txt {dir}/ipset/ 2>/dev/null\n\
cd {dir} && sh install_easy.sh\n",
        url = ow_url(s),
        dir = dir
    )
}

pub fn ow_uninstall() -> String {
    "cd /opt/zapret2 && sh uninstall_easy.sh\ncd / && rm -rf /opt/zapret2\n".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> AppSettings {
        let mut s = AppSettings::default();
        s.legacy_mut().tls_strategy = "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5:ip_ttl=4 --lua-desync=multidisorder:pos=1,midsld".into();
        s.legacy_mut().quic_strategy = "--lua-desync=fake:blob=fake_default_quic:repeats=6".into();
        s
    }

    #[test]
    fn split() {
        assert_eq!(
            split_args(r#"--a=1 "--b=x y" '--c=z'"#),
            vec!["--a=1", "--b=x y", "--c=z"]
        );
    }

    #[test]
    fn conf_layout() {
        let c = build_conf(&st()).unwrap();
        let lines: Vec<&str> = c.conf.lines().collect();
        assert_eq!(lines[0], "--wf-tcp-out=443", "ipv6 on: no l3 restriction");
        assert!(
            c.conf.contains("windivert_part.quic_initial_ietf.txt"),
            "QUIC uses a payload filter"
        );
        assert!(!c.conf.contains("--wf-udp-out"), "no full UDP interception");
        assert!(
            c.conf.contains("--out-range=-d10"),
            "TCP profile limited to 10 data packets"
        );
        assert_eq!(
            c.conf.matches("--payload=tls_client_hello").count(),
            1,
            "payload not duplicated"
        );
        assert!(c.conf.contains("--payload=quic_initial"));
        assert!(c.conf.contains("--new"));
        assert!(c.conf.contains("ip6_ttl=4"), "IPv6 TTL counterpart added");
        assert!(c.files.is_empty(), "no hostlist by default: all traffic");
    }

    #[test]
    fn conf_ipv4_only_and_empty_payload() {
        let mut s = st();
        s.ipv6 = false;
        s.legacy_mut().tls_strategy = "--lua-desync=fake:blob=fake_default_tls:ip_ttl=3 --payload=empty --out-range=s1<d1 --lua-desync=pktmod:ip_ttl=1".into();
        let c = build_conf(&s).unwrap();
        assert_eq!(c.conf.lines().next().unwrap(), "--wf-l3=ipv4");
        assert!(
            c.conf.contains("--wf-tcp-empty=1"),
            "empty packets needed for pktmod"
        );
        assert!(!c.conf.contains("ip6_ttl"));
    }

    #[test]
    fn conf_specific_profiles_come_first() {
        let mut s = st();
        s.legacy_mut().tls_extra.push(crate::settings::Extra {
            args: "--payload=tls_client_hello --lua-desync=multisplit:pos=2".into(),
            hosts: "a.com\nb.com".into(),
        });
        let c = build_conf(&s).unwrap();
        let first_host = c.conf.find("--hostlist=").unwrap();
        let general = c.conf.find("tcp_md5").unwrap();
        assert!(
            first_host < general,
            "specific profile precedes the general one"
        );
        assert_eq!(c.files.len(), 1);
        assert!(c.files[0].1.contains("a.com"));
    }

    #[test]
    fn conf_hostlist_optional() {
        let mut s = st();
        s.legacy_mut().use_hostlist = true;
        s.legacy_mut().hosts = "x.com".into();
        let c = build_conf(&s).unwrap();
        assert!(c.conf.contains("--hostlist="));
        assert_eq!(c.files.len(), 1);
        s.legacy_mut().tls_strategy.clear();
        s.legacy_mut().quic_strategy.clear();
        assert!(build_conf(&s).is_none());
    }

    #[test]
    fn ipv6_augment() {
        let a = augment_ipv6("--lua-desync=fake:ip_ttl=5 --lua-desync=fake:ip_autottl=-2,3-20 --lua-desync=x:ip_ttl=3:ip6_ttl=9");
        assert!(a.contains("fake:ip_ttl=5:ip6_ttl=5"));
        assert!(a.contains("ip6_autottl=-2,3-20"));
        assert!(a.contains("x:ip_ttl=3:ip6_ttl=9") && !a.contains("ip6_ttl=3"));
    }

    #[test]
    fn sweep_conf_is_isolated() {
        let c = sweep_conf(&AppSettings::default(), "--lua-desync=syndata", false);
        assert!(c.contains("--wf-priority=2000") && c.contains("--wf-l3=ipv4"));
        assert!(
            !c.contains("--payload=tls_client_hello"),
            "syndata gets no default payload"
        );
        assert!(!c.contains("--hostlist"));
    }

    #[test]
    fn new_scripts() {
        let s = st();
        let c = site_check(&["a.com".to_string(), "b'c.com".to_string()]);
        assert!(c.contains("'a.com', 'b''c.com'") && c.contains("CHECK|"));
        let dl = download(&s).unwrap();
        assert!(dl.contains("sha256sum.txt") && dl.contains("bol-van/zapret2"));
        assert!(
            !dl.contains("zapret-win-bundle"),
            "only the zapret2 repository is used"
        );
        assert!(
            update(&s).unwrap().contains(".version") && probe(&s).unwrap().contains("version=")
        );
        assert!(diagnostics(&s, "x.log").contains("DIAG|"));
        let u = self_update(
            &format!("{}v1/zapret2-easy.exe", release_prefix()),
            &format!("{}v1/SHA256SUMS", release_prefix()),
            r"C:\app\z.exe",
            42,
        )
        .unwrap();
        assert!(u.contains("Wait-Process -Id 42") && u.contains("RESTART"));
        assert!(ssh_args(&s).contains(&"BatchMode=yes".to_string()));
        assert!(self_check().contains("releases/latest"));
        assert!(import_url("https://x/l.txt").contains("LIST|"));
    }

    #[test]
    fn quoting() {
        assert_eq!(ps_quote("C:\\it's"), "'C:\\it''s'");
    }

    #[test]
    fn openwrt_install_has_config() {
        let mut s = st();
        s.legacy_mut().use_hostlist = true;
        s.legacy_mut().hosts = "x.com".into();
        let t = ow_install(&s);
        assert!(t.contains("MODE_FILTER=none"));
        assert!(t.contains("--hostlist=/opt/zapret2/ipset/zapret-hosts-user.txt"));
        assert!(t.contains("--out-range=-d10") && t.contains("ip6_ttl=4"));
        assert!(t.contains("sh install_easy.sh"));
    }
}

/// Every PowerShell script this module can produce, for the tests of both languages and the
/// `scripts` CI job. The router scripts are shell scripts and are not listed.
#[cfg(test)]
pub(crate) fn powershell_scripts() -> Vec<(&'static str, String)> {
    let mut s = AppSettings::default();
    s.uninstall_all();
    vec![
        ("download", download(&s).unwrap()),
        ("probe", probe(&s).unwrap()),
        ("diagnostics", diagnostics(&s, "x.log")),
        ("service-install", service_install(&s).unwrap()),
        ("service-start", service_start()),
        ("service-stop", service_stop()),
        ("service-autostart-on", service_autostart(true)),
        ("service-autostart-off", service_autostart(false)),
        ("update", update(&s).unwrap()),
        ("uninstall", uninstall(&s).unwrap()),
        (
            "site-check",
            site_check(&["example.com".to_string(), "example.org".to_string()]),
        ),
        ("self-check", self_check()),
        (
            "self-update",
            self_update(
                &format!("{}v1/zapret2-easy.exe", release_prefix()),
                &format!("{}v1/SHA256SUMS", release_prefix()),
                "C:\\a.exe",
                1,
            )
            .unwrap(),
        ),
        ("import-url", import_url("https://example.com/list.txt")),
    ]
}

#[cfg(test)]
mod script_export_tests {
    use super::*;

    #[test]
    fn s0b_9_every_script_is_exported_in_both_languages_for_the_parser() {
        // A fixed folder, so the `scripts` CI job finds the files without a new environment variable.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("ps-scripts");
        std::fs::create_dir_all(&dir).unwrap();
        let scripts = powershell_scripts();
        assert!(scripts.len() >= 14);
        for (name, script) in scripts {
            assert!(!script.trim().is_empty(), "{name}");
            for (lang, en) in [("ru", false), ("en", true)] {
                // The BOM tells Windows PowerShell 5.1 that the file is UTF-8, as the runner writes it.
                let text = format!("\u{feff}{}", crate::i18n::localize(en, script.clone()));
                std::fs::write(dir.join(format!("{name}.{lang}.ps1")), text).unwrap();
            }
        }
        assert!(dir.join("download.en.ps1").exists());
    }
}

#[cfg(test)]
mod slice1_tests {
    use super::*;

    fn settings() -> AppSettings {
        AppSettings::default()
    }

    fn with_folder(folder: &str) -> AppSettings {
        AppSettings {
            install_dir: folder.into(),
            ..AppSettings::default()
        }
    }

    fn all_both_languages() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (name, script) in powershell_scripts() {
            for (lang, en) in [("ru", false), ("en", true)] {
                out.push((
                    format!("{name}.{lang}"),
                    crate::i18n::localize(en, script.clone()),
                ));
            }
        }
        out
    }

    fn slice1_scripts() -> Vec<(&'static str, String)> {
        let s = settings();
        let mut all = AppSettings {
            remove_windivert: true,
            remove_files: true,
            ..s.clone()
        };
        all.install_dir = s.install_dir.clone();
        vec![
            ("download", download(&s).unwrap()),
            ("update", update(&s).unwrap()),
            ("uninstall", uninstall(&all).unwrap()),
            ("probe", probe(&s).unwrap()),
        ]
    }

    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` is missing"))
    }

    // ------------------------------------------------------------------ S1.1

    /// `owner/repo` of every GitHub address in a text, also behind `api.github.com/repos/`.
    fn repositories(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(i) = rest.find("github.com/") {
            let tail = &rest[i + "github.com/".len()..];
            rest = tail;
            let tail = tail.strip_prefix("repos/").unwrap_or(tail);
            let mut parts = tail.split(['/', '\'', '"', ' ', '$']);
            if let (Some(owner), Some(repo)) = (parts.next(), parts.next()) {
                if !owner.is_empty() && !repo.is_empty() {
                    found.push(format!("{owner}/{repo}"));
                }
            }
        }
        found
    }

    #[test]
    fn s1_1_no_slice_script_names_another_repository() {
        for (name, script) in slice1_scripts() {
            assert!(!script.contains("zapret-win-bundle"), "{name}");
            for repo in repositories(&script) {
                assert_eq!(repo, "bol-van/zapret2", "{name}");
            }
        }
        assert!(repositories(&download(&settings()).unwrap())
            .iter()
            .any(|r| r == "bol-van/zapret2"));
    }

    #[test]
    fn s1_1_the_repository_finder_sees_other_owners() {
        assert_eq!(
            repositories("https://github.com/evil/thing/releases"),
            vec!["evil/thing"]
        );
        assert_eq!(
            repositories("api.github.com/repos/a/b/x and github.com/c/d"),
            vec!["a/b", "c/d"]
        );
    }

    #[test]
    fn s1_1_scripts_in_both_languages_have_no_foreign_repository() {
        for (name, script) in all_both_languages() {
            if name.starts_with("self-") {
                continue; // the program's own update uses the program's repository (slice 5)
            }
            assert!(!script.contains("zapret-win-bundle"), "{name}");
        }
    }

    // ------------------------------------------------------------------ S1.2

    #[test]
    fn s1_2_the_tag_comes_from_the_api_then_from_the_redirect() {
        for script in [download(&settings()).unwrap(), update(&settings()).unwrap()] {
            let api = pos(
                &script,
                "api.github.com/repos/bol-van/zapret2/releases/latest",
            );
            let redirect = pos(&script, "github.com/bol-van/zapret2/releases/latest')");
            assert!(api < redirect);
            assert!(
                script.contains("AllowAutoRedirect = $false")
                    && script.contains("Headers['Location']")
            );
        }
    }

    #[test]
    fn s1_2_when_both_sources_fail_the_script_stops_before_any_download_or_copy() {
        for script in [download(&settings()).unwrap(), update(&settings()).unwrap()] {
            let stop = pos(
                &script,
                "Could not determine the latest zapret2 version. Nothing was installed",
            );
            assert!(stop < pos(&script, "Invoke-WebRequest"));
            assert!(stop < pos(&script, "Copy-Item"));
            assert!(script.contains("if (-not $tag) { throw"));
        }
    }

    #[test]
    fn s1_2_a_tag_that_does_not_look_like_a_version_is_dropped() {
        let script = download(&settings()).unwrap();
        assert!(script.contains(r"if ($tag -notmatch '^v?\d[0-9A-Za-z._-]*$') { return $null }"));
    }

    // ------------------------------------------------------------------ S1.3

    /// Reference model of the comparison the script performs. `hash_of` gives the SHA-256 of a
    /// file of the unpacked archive, or `None` when the archive has no such file.
    struct Outcome {
        compared: usize,
        mismatched: Vec<String>,
    }

    impl Outcome {
        fn installs(&self) -> bool {
            self.compared > 0 && self.mismatched.is_empty()
        }
    }

    fn parse_sum_line(line: &str) -> Option<(String, String)> {
        let hash = line
            .get(..64)
            .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let rest = &line[64..];
        let spaced = rest.trim_start();
        if spaced.len() == rest.len() {
            return None;
        }
        let path = spaced.strip_prefix('*').unwrap_or(spaced).trim();
        if path.is_empty() {
            return None;
        }
        let rel = match path.find(['/', '\\']) {
            Some(i) if i > 0 => &path[i + 1..],
            _ => path,
        };
        Some((hash.to_lowercase(), rel.to_string()))
    }

    fn compare_sums(sums: &str, hash_of: impl Fn(&str) -> Option<String>) -> Outcome {
        let mut out = Outcome {
            compared: 0,
            mismatched: Vec::new(),
        };
        for line in sums.lines() {
            let Some((hash, rel)) = parse_sum_line(line) else {
                continue;
            };
            if let Some(actual) = hash_of(&rel) {
                out.compared += 1;
                if actual.to_lowercase() != hash {
                    out.mismatched.push(rel);
                }
            }
        }
        out
    }

    const EMPTY_HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    const HASH_A: &str = "d7b7c17965b63647d89974686696d073b6776196c79fc510568339197f62470c";

    #[test]
    fn s1_3_the_real_sha256sum_file_compares_clean_when_every_file_matches() {
        let sums = include_str!("../tests/fixtures/sha256sum-v1.0.7.txt");
        let expected: std::collections::HashMap<String, String> = sums
            .lines()
            .filter_map(parse_sum_line)
            .map(|(h, p)| (p, h))
            .collect();
        assert_eq!(expected.len(), 60);
        let out = compare_sums(sums, |rel| expected.get(rel).cloned());
        assert_eq!(out.compared, 60);
        assert!(out.installs());
        assert!(expected.contains_key("binaries/windows-x86_64/winws2.exe"));
    }

    #[test]
    fn s1_3_one_differing_file_stops_the_install() {
        let sums = include_str!("../tests/fixtures/sha256sum-v1.0.7.txt");
        let out = compare_sums(sums, |rel| {
            Some(if rel.ends_with("winws2.exe") {
                HASH_A.to_string()
            } else {
                "0".repeat(64)
            })
        });
        assert!(!out.installs());
        assert!(out.mismatched.iter().any(|p| p.ends_with("winws2.exe")));
    }

    #[test]
    fn s1_3_a_star_before_the_path_is_accepted() {
        let line = format!("{HASH_A} *zapret2-v1/lua/a.lua");
        assert_eq!(
            parse_sum_line(&line),
            Some((HASH_A.to_string(), "lua/a.lua".to_string()))
        );
        let out = compare_sums(&line, |_| Some(HASH_A.to_string()));
        assert!(out.installs());
    }

    #[test]
    fn s1_3_the_archive_folder_prefix_is_removed_once() {
        let line = format!("{HASH_A}  zapret2-v1.0.7/binaries/windows-x86_64/winws2.exe");
        assert_eq!(
            parse_sum_line(&line).unwrap().1,
            "binaries/windows-x86_64/winws2.exe"
        );
        let backslash = format!("{HASH_A}  zapret2-v1.0.7\\lua\\a.lua");
        assert_eq!(parse_sum_line(&backslash).unwrap().1, "lua\\a.lua");
        let bare = format!("{HASH_A}  file.txt");
        assert_eq!(parse_sum_line(&bare).unwrap().1, "file.txt");
    }

    #[test]
    fn s1_3_an_empty_file_is_compared_like_any_other() {
        let line = format!("{EMPTY_HASH}  zapret2-v1/empty.lua");
        let ok = compare_sums(&line, |_| Some(EMPTY_HASH.to_string()));
        assert!(ok.installs() && ok.compared == 1);
        let bad = compare_sums(&line, |_| Some(HASH_A.to_string()));
        assert!(!bad.installs());
    }

    #[test]
    fn s1_3_a_listed_file_that_the_archive_lacks_is_skipped() {
        let sums = format!("{HASH_A}  zapret2-v1/a.lua\n{EMPTY_HASH}  zapret2-v1/b.lua");
        let out = compare_sums(&sums, |rel| {
            (rel == "b.lua").then(|| EMPTY_HASH.to_string())
        });
        assert_eq!(out.compared, 1);
        assert!(out.installs());
    }

    #[test]
    fn s1_3_zero_compared_files_install_nothing() {
        let sums = format!("{HASH_A}  zapret2-v1/a.lua");
        let out = compare_sums(&sums, |_| None);
        assert_eq!(out.compared, 0);
        assert!(!out.installs());
        assert!(!compare_sums("", |_| Some(HASH_A.to_string())).installs());
    }

    #[test]
    fn s1_3_lines_that_are_not_checksums_are_ignored() {
        for line in [
            "",
            "# comment",
            "abc  file",
            &format!("{HASH_A}file"),
            &format!("{HASH_A}  "),
            &format!("{}  x", "g".repeat(64)),
        ] {
            assert_eq!(parse_sum_line(line), None, "{line:?}");
        }
        assert_eq!(
            parse_sum_line(&format!("{}  A/b", HASH_A.to_uppercase()))
                .unwrap()
                .0,
            HASH_A
        );
    }

    #[test]
    fn s1_3_the_script_uses_the_same_patterns_and_stops_before_copying() {
        for script in [download(&settings()).unwrap(), update(&settings()).unwrap()] {
            assert!(script.contains(SUM_LINE) && script.contains(SUM_PREFIX));
            assert!(script.contains("zapret2-$tag.zip") && script.contains("$base/sha256sum.txt"));
            let zero = pos(
                &script,
                "if ($n -eq 0) { throw 'Could not verify the checksums' }",
            );
            let differ = pos(&script, "if ($bad -gt 0) { throw");
            assert!(zero < differ);
            assert!(differ < pos(&script, "Copy-Item -Path (Join-Path $src '*')"));
            assert!(script.contains("Get-FileHash -LiteralPath $p -Algorithm SHA256"));
            assert!(script.contains("Test-Path -LiteralPath $p -PathType Leaf"));
        }
    }

    // ------------------------------------------------------------------ S1.4

    #[test]
    fn s1_4_the_six_needed_files_are_checked_before_copying() {
        assert_eq!(NEEDED.len(), 6);
        for script in [download(&settings()).unwrap(), update(&settings()).unwrap()] {
            let check = pos(&script, "foreach ($f in $need)");
            for file in NEEDED {
                assert!(script.contains(&ps_quote(file)), "{file}");
                assert!(pos(&script, &ps_quote(file)) < check);
            }
            assert!(check < pos(&script, "Copy-Item -Path (Join-Path $src '*')"));
        }
        for file in [
            "winws2.exe",
            "WinDivert64.sys",
            "WinDivert.dll",
            "cygwin1.dll",
            "zapret-lib.lua",
            "zapret-antidpi.lua",
        ] {
            assert!(NEEDED.iter().any(|n| n.ends_with(file)), "{file}");
        }
    }

    // ------------------------------------------------------------------ S1.5

    #[test]
    fn s1_5_a_32_bit_windows_is_refused_before_anything_is_downloaded() {
        let script = download(&settings()).unwrap();
        let check = pos(
            &script,
            "if (-not [Environment]::Is64BitOperatingSystem) { throw",
        );
        assert!(script.contains("a 64-bit Windows 10 or 11. Nothing was installed"));
        assert!(check < pos(&script, "Get-LatestTag\n"));
        assert!(check < pos(&script, "Invoke-WebRequest"));
    }

    // ------------------------------------------------------------------ S1.6

    #[test]
    fn s1_6_both_install_and_update_write_the_tag_to_the_version_file() {
        assert!(download(&settings())
            .unwrap()
            .contains("Set-Content -Path (Join-Path $dir '.version') -Value $tag -Encoding ASCII"));
        assert!(update(&settings())
            .unwrap()
            .contains("Set-Content -Path $verFile -Value $tag -Encoding ASCII"));
    }

    #[test]
    fn s1_6_probe_reports_the_four_values_and_the_parser_reads_them() {
        let script = probe(&settings()).unwrap();
        assert!(script.contains(r#"Write-Output "installed=$e;conf=$c;service=$st;version=$v""#));
        let p =
            crate::parse::parse_probe("installed=True;conf=False;service=Running;version=v1.0.7")
                .unwrap();
        assert_eq!(
            p,
            crate::parse::Probe {
                installed: true,
                conf: false,
                service: "Running".into(),
                version: "v1.0.7".into()
            }
        );
        let none =
            crate::parse::parse_probe("installed=False;conf=False;service=None;version=").unwrap();
        assert!(!none.installed && none.service == "None" && none.version.is_empty());
    }

    #[test]
    fn s1_6_other_output_lines_are_not_a_probe() {
        for line in ["", "Done", "service=Running", "CHECK|a.com|1|5|200"] {
            assert!(crate::parse::parse_probe(line).is_none(), "{line:?}");
        }
        assert!(
            crate::parse::parse_probe("  installed=True;conf=True;service=Stopped;version=v2  ")
                .unwrap()
                .installed
        );
    }

    // ------------------------------------------------------------------ S1.7

    #[test]
    fn s1_7_the_same_tag_changes_nothing_and_says_so() {
        let script = update(&settings()).unwrap();
        let same = pos(&script, "if ($tag -eq $cur) {");
        assert!(script.contains("Already up to date, no update needed"));
        assert!(script[same..].contains("return"));
        assert!(same < pos(&script, "Invoke-WebRequest"));
        assert!(same < pos(&script, "Stop-Service"));
    }

    #[test]
    fn s1_7_a_new_tag_stops_the_service_backs_up_three_folders_then_copies() {
        let script = update(&settings()).unwrap();
        let stop = pos(&script, "if ($wasRunning) { Stop-Service");
        let backup = pos(&script, "'backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss')");
        let copy = pos(
            &script,
            "Copy-Item -Path (Join-Path $src '*') -Destination $dir -Recurse -Force",
        );
        let version = pos(&script, "Set-Content -Path $verFile");
        let restart = pos(&script, "if ($wasRunning) { Start-Service");
        assert!(stop < backup && backup < copy && copy < version && version < restart);
        assert!(script.contains(r"@('binaries\windows-x86_64', 'lua', 'files')"));
        assert!(script.contains("$wasRunning = $svc -and $svc.Status -eq 'Running'"));
    }

    #[test]
    fn s1_7_the_user_configuration_and_lists_are_never_removed_or_overwritten() {
        let script = update(&settings()).unwrap();
        assert!(
            !script.contains("guide.conf")
                || script.contains("guide.conf and the domain list were kept")
        );
        assert!(!script.contains("Remove-Item -Path $dir") && !script.contains("Remove-Item $dir"));
        assert!(script.contains("Remove-Item $tmp -Recurse -Force"));
    }

    // ------------------------------------------------------------------ S1.8

    #[test]
    fn s1_8_uninstall_always_stops_and_deletes_the_service_and_reports_a_leftover() {
        for s in [
            settings(),
            AppSettings {
                remove_windivert: true,
                remove_files: true,
                ..settings()
            },
        ] {
            let script = uninstall(&s).unwrap();
            assert!(script.contains("Stop-Service -Name 'winws2' -Force"));
            assert!(script.contains("sc.exe delete 'winws2'"));
            assert!(script.contains("could not remove the service. Restart Windows and retry"));
            assert!(script.contains(
                "Get-Process winws2 -ErrorAction SilentlyContinue | Stop-Process -Force"
            ));
        }
    }

    #[test]
    fn s1_8_drivers_and_the_folder_go_only_when_asked() {
        let plain = uninstall(&settings()).unwrap();
        assert!(!plain.contains("WinDivert") && !plain.contains("Remove-Item"));
        let drivers = uninstall(&AppSettings {
            remove_windivert: true,
            ..settings()
        })
        .unwrap();
        assert!(drivers.contains("'WinDivert', 'WinDivert14'") && !drivers.contains("Remove-Item"));
        let folder = uninstall(&AppSettings {
            remove_files: true,
            ..settings()
        })
        .unwrap();
        assert!(
            folder.contains("Remove-Item -Path 'C:\\zapret2' -Recurse -Force")
                && !folder.contains("WinDivert")
        );
    }

    // ------------------------------------------------------------------ S1.9

    #[test]
    fn s1_9_the_english_version_of_every_script_has_no_russian_letters() {
        for (name, script) in all_both_languages() {
            let has = script
                .chars()
                .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
            if name.ends_with(".en") {
                assert!(!has, "{name}");
            }
        }
    }

    // ------------------------------------------------------------------ S1.10

    #[test]
    fn s1_10_a_folder_with_a_space_generates_no_script() {
        let s = with_folder("C:\\Program Files\\zapret2");
        assert_eq!(download(&s).unwrap_err(), ErrorCode::ContainsSpace);
        assert_eq!(update(&s).unwrap_err(), ErrorCode::ContainsSpace);
        assert_eq!(uninstall(&s).unwrap_err(), ErrorCode::ContainsSpace);
        assert_eq!(probe(&s).unwrap_err(), ErrorCode::ContainsSpace);
    }

    #[test]
    fn s1_10_an_empty_folder_or_a_control_character_generates_no_script() {
        assert_eq!(download(&with_folder("")).unwrap_err(), ErrorCode::Required);
        assert_eq!(
            probe(&with_folder("C:\\z\u{7}")).unwrap_err(),
            ErrorCode::ControlCharacter
        );
        assert_eq!(
            update(&with_folder("C:\\z\n2")).unwrap_err(),
            ErrorCode::ControlCharacter
        );
    }

    #[test]
    fn s1_10_a_valid_folder_generates_every_script() {
        for folder in ["C:\\zapret2", "D:\\tools\\z2\\", "C:\\it's"] {
            let s = with_folder(folder);
            assert!(
                download(&s).is_ok()
                    && update(&s).is_ok()
                    && uninstall(&s).is_ok()
                    && probe(&s).is_ok(),
                "{folder}"
            );
        }
    }

    #[test]
    fn s1_10_the_log_line_for_a_rejected_folder_is_in_both_languages() {
        for code in [
            ErrorCode::ContainsSpace,
            ErrorCode::ControlCharacter,
            ErrorCode::Required,
        ] {
            let (ru, en) = (
                crate::app::folder_error(code, false),
                crate::app::folder_error(code, true),
            );
            assert_ne!(ru, en);
            assert!(en.starts_with("The install folder is not valid"));
        }
    }
}

#[cfg(test)]
mod slice3_tests {
    use super::*;

    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` is missing"))
    }

    // ------------------------------------------------------------------ S3.1

    #[test]
    fn s3_1_the_binary_path_is_the_quoted_exe_and_the_quoted_conf_after_an_at_sign() {
        let script = service_install(&AppSettings::default()).unwrap();
        assert!(script.contains(r#"$bin = '"' + $exe + '" @"' + $conf + '"'"#));
        assert!(script.contains(r"$exe = 'C:\zapret2\binaries\windows-x86_64\winws2.exe'"));
        assert!(script.contains(r"$conf = 'C:\zapret2\guide.conf'"));
        assert!(script.contains("-BinaryPathName $bin"));
    }

    #[test]
    fn s3_1_the_service_is_created_automatic_and_started() {
        let script = service_install(&AppSettings::default()).unwrap();
        assert!(script.contains("-StartupType Automatic"));
        assert!(
            pos(&script, "New-Service -Name 'winws2'")
                < pos(&script, "Start-Service -Name 'winws2'")
        );
    }

    #[test]
    fn s3_1_an_existing_service_of_the_same_name_is_removed_before_the_new_one_is_created() {
        let script = service_install(&AppSettings::default()).unwrap();
        let exists = pos(
            &script,
            "if (Get-Service -Name 'winws2' -ErrorAction SilentlyContinue)",
        );
        let stop = pos(&script, "Stop-Service -Name 'winws2' -Force");
        let delete = pos(&script, "sc.exe delete 'winws2'");
        let create = pos(&script, "New-Service -Name 'winws2'");
        assert!(exists < stop && stop < delete && delete < create);
    }

    #[test]
    fn s3_1_a_missing_configuration_stops_the_script_before_anything_changes() {
        let script = service_install(&AppSettings::default()).unwrap();
        let check = pos(&script, "if (-not (Test-Path $conf)) { throw");
        assert!(check < pos(&script, "Stop-Service") && check < pos(&script, "New-Service"));
    }

    #[test]
    fn s3_1_a_quote_in_the_folder_is_escaped_for_powershell() {
        let s = AppSettings {
            install_dir: "C:\\it's".into(),
            ..AppSettings::default()
        };
        let script = service_install(&s).unwrap();
        assert!(
            script.contains(r"$conf = 'C:\it''s\guide.conf'"),
            "{script}"
        );
    }

    #[test]
    fn s3_1_a_folder_with_a_space_generates_no_service_script() {
        let s = AppSettings {
            install_dir: "C:\\Program Files\\z".into(),
            ..AppSettings::default()
        };
        assert_eq!(service_install(&s).unwrap_err(), ErrorCode::ContainsSpace);
    }

    // ------------------------------------------------------------------ S3.2

    #[test]
    fn s3_2_start_is_enabled_only_for_a_stopped_service() {
        for (status, start) in [
            ("Stopped", true),
            ("Running", false),
            ("None", false),
            ("", false),
            ("StartPending", false),
            ("Paused", false),
        ] {
            assert_eq!(service_actions(status).start, start, "{status:?}");
        }
    }

    #[test]
    fn s3_2_stop_is_enabled_only_for_a_running_service() {
        for (status, stop) in [
            ("Running", true),
            ("Stopped", false),
            ("None", false),
            ("", false),
            ("StopPending", false),
        ] {
            assert_eq!(service_actions(status).stop, stop, "{status:?}");
        }
    }

    #[test]
    fn s3_2_the_start_type_buttons_need_an_existing_service() {
        for (status, exists) in [
            ("Running", true),
            ("Stopped", true),
            ("Paused", true),
            ("StartPending", true),
            ("None", false),
            ("", false),
        ] {
            let a = service_actions(status);
            assert_eq!(
                (a.autostart_on, a.autostart_off),
                (exists, exists),
                "{status:?}"
            );
        }
    }

    #[test]
    fn s3_2_start_and_stop_are_never_both_enabled() {
        for status in [
            "Running",
            "Stopped",
            "None",
            "",
            "Paused",
            "StartPending",
            "x",
        ] {
            let a = service_actions(status);
            assert!(!(a.start && a.stop), "{status:?}");
        }
    }

    // ------------------------------------------------------------------ S3.3

    #[test]
    fn s3_3_stop_does_not_touch_the_start_type() {
        let script = service_stop();
        assert!(script.contains("Stop-Service -Name 'winws2' -Force"));
        for forbidden in [
            "Set-Service",
            "StartupType",
            "sc.exe config",
            "sc.exe delete",
        ] {
            assert!(!script.contains(forbidden), "{forbidden}");
        }
        assert!(script.contains("Autostart is kept"));
    }

    #[test]
    fn s3_3_disabling_autostart_does_not_stop_a_running_service() {
        for on in [true, false] {
            let script = service_autostart(on);
            for forbidden in [
                "Stop-Service",
                "Start-Service",
                "Restart-Service",
                "sc.exe stop",
                "taskkill",
            ] {
                assert!(!script.contains(forbidden), "{forbidden}");
            }
            assert!(script.contains(&format!(
                "Set-Service -Name 'winws2' -StartupType {}",
                if on { "Automatic" } else { "Manual" }
            )));
        }
    }

    #[test]
    fn s3_3_start_only_starts_the_service() {
        let script = service_start();
        assert!(script.contains("Start-Service -Name 'winws2'"));
        assert!(!script.contains("Set-Service") && !script.contains("Stop-Service"));
    }
}

#[cfg(test)]
mod slice4_tests {
    use super::*;

    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` is missing"))
    }

    fn sites(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("site{i}.example")).collect()
    }

    // ------------------------------------------------------------------ S4.1

    #[test]
    fn s4_1_the_check_script_prints_one_check_line_per_site() {
        let script = site_check(&sites(3));
        assert!(script.contains(
            r#"Write-Host ("CHECK|{0}|{1}|{2}|{3}" -f $d, $ok, $sw.ElapsedMilliseconds, $code)"#
        ));
        assert_eq!(
            script.matches("Write-Host (\"CHECK|").count(),
            1,
            "one print inside one loop"
        );
        assert!(script.contains("foreach ($d in $domains)"));
        for d in sites(3) {
            assert!(script.contains(&format!("'{d}'")));
        }
    }

    #[test]
    fn s4_1_the_fields_are_the_domain_a_zero_or_one_the_milliseconds_and_the_status() {
        let script = site_check(&sites(1));
        assert!(script.contains("$ok = if ($exit -eq 0) { 1 } else { 0 }"));
        assert!(script.contains("-w '%{http_code}'"));
        assert!(script.contains("--connect-timeout 5 -m 10"));
    }

    #[test]
    fn s4_1_a_run_checks_at_most_16_sites() {
        assert_eq!(MAX_CHECK, 16);
        let script = site_check(&sites(40));
        assert_eq!(script.matches(".example'").count(), 16);
        assert!(script.contains("'site15.example'") && !script.contains("'site16.example'"));
        let few = site_check(&sites(2));
        assert_eq!(few.matches(".example'").count(), 2);
        assert_eq!(site_check(&[]).matches(".example'").count(), 0);
    }

    // ------------------------------------------------------------------ S4.4

    #[test]
    fn s4_4_the_report_names_every_required_item() {
        let script = diagnostics(&AppSettings::default(), "C:\\log.txt");
        for needle in [
            "zapret2-easy ",
            "settings schema ",
            "$os.Caption + ' ' + $os.Version + ' build ' + $os.BuildNumber",
            "Add ('Administrator: ' + $adm)",
            "sc.exe query winws2",
            "sc.exe query windivert",
            "Get-Process winws2",
            "winws2.exe sha256 ' + (Get-FileHash $exe).Hash",
            "Section 'guide.conf'",
            "Measure-Object).Count",
            "Section 'Application log'",
        ] {
            assert!(script.contains(needle), "{needle}");
        }
    }

    #[test]
    fn s4_4_the_report_carries_the_program_and_schema_versions() {
        let script = diagnostics(&AppSettings::default(), "C:\\log.txt");
        assert!(script.contains(&format!(
            "zapret2-easy {} (settings schema {})",
            env!("CARGO_PKG_VERSION"),
            crate::model::storage::SCHEMA
        )));
    }

    // ------------------------------------------------------------------ S4.5

    const SENTINEL: &str = "SENTINEL-7f3a9c";

    fn loud_settings() -> AppSettings {
        let mut s = AppSettings {
            ow_host: format!("{SENTINEL}-host"),
            ow_port: format!("{SENTINEL}-port"),
            ow_lan: format!("{SENTINEL}-lan"),
            ow_version: format!("{SENTINEL}-version"),
            list_src: format!("https://{SENTINEL}.example/list.txt"),
            cfg_path: format!("C:\\{SENTINEL}\\cfg.json"),
            domains: format!("{SENTINEL}.example"),
            ..AppSettings::default()
        };
        let l = s.legacy_mut();
        l.tls_strategy = format!("--{SENTINEL}-tls");
        l.quic_strategy = format!("--{SENTINEL}-quic");
        l.hosts = format!("{SENTINEL}-hosts.example");
        s
    }

    #[test]
    fn s4_5_no_setting_value_reaches_the_generated_script() {
        let script = diagnostics(&loud_settings(), "C:\\temp\\log.txt");
        assert!(!script.contains(SENTINEL));
    }

    #[test]
    fn s4_5_the_script_reads_no_settings_file_key_or_environment() {
        let script = diagnostics(&AppSettings::default(), "C:\\log.txt");
        for forbidden in [
            "settings.json",
            ".ssh",
            "id_rsa",
            "id_ed25519",
            "Env:",
            "Invoke-WebRequest",
            "Invoke-RestMethod",
            "Send-MailMessage",
            "ssh.exe",
            "Get-Credential",
        ] {
            assert!(!script.contains(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn s4_5_log_lines_that_look_secret_are_removed_before_the_report() {
        let lines: Vec<String> = [
            "Installed zapret2 v1.0.7",
            "token=SENTINEL-log-1",
            "ssh password: SENTINEL-log-2",
            "Authorization: Bearer SENTINEL-log-3",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            "github_pat_SENTINEL",
            "ghp_SENTINEL",
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl",
            "key A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8",
            "Done",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let report = report_log(&lines);
        assert!(!report.contains("SENTINEL"), "{report}");
        assert!(!report.contains("AAAAC3"), "{report}");
        assert!(report.contains("Installed zapret2 v1.0.7") && report.ends_with("Done"));
        assert_eq!(report.lines().count(), lines.len());
    }

    #[test]
    fn s4_5_ordinary_log_lines_stay() {
        let lines: Vec<String> = [
            "youtube.com: reachable, 230 ms",
            "C:\\zapret2\\binaries\\windows-x86_64\\winws2.exe",
            "Files verified: 7",
            "https://github.com/bol-van/zapret2/releases/download/v1.0.7/zapret2-v1.0.7.zip",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(report_log(&lines), lines.join("\n"));
    }

    // ------------------------------------------------------------------ S4.6

    #[test]
    fn s4_6_the_report_goes_to_documents_with_a_time_stamp_in_its_name() {
        let script = diagnostics(&AppSettings::default(), "C:\\log.txt");
        assert!(script.contains("[Environment]::GetFolderPath('MyDocuments')"));
        assert!(script.contains(
            "'zapret2-easy-diagnostics-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.txt'"
        ));
        assert!(
            pos(&script, "Set-Content -Path $out") < pos(&script, "Write-Host ('DIAG|' + $out)")
        );
    }

    #[test]
    fn s4_6_the_report_is_not_uploaded_anywhere() {
        let script = diagnostics(&AppSettings::default(), "C:\\log.txt");
        for forbidden in [
            "http://",
            "https://",
            "Invoke-",
            "curl",
            "Start-BitsTransfer",
            "Net.WebClient",
        ] {
            assert!(!script.contains(forbidden), "{forbidden}");
        }
    }
}

#[cfg(test)]
mod slice5_tests {
    use super::*;

    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` is missing"))
    }

    fn urls() -> (String, String) {
        (
            format!("{}v1.2.3/zapret2-easy.exe", release_prefix()),
            format!("{}v1.2.3/SHA256SUMS", release_prefix()),
        )
    }

    fn update_script() -> String {
        let (exe, sums) = urls();
        self_update(&exe, &sums, "C:\\app\\zapret2-easy.exe", 4242).unwrap()
    }

    // ------------------------------------------------------------------ S5.3

    #[test]
    fn s5_3_versions_compare_by_their_numeric_parts() {
        for (tag, current, newer) in [
            ("v0.10.0", "0.9.0", true),
            ("v0.9.0", "0.10.0", false),
            ("v1.0.0", "0.99.99", true),
            ("0.3.1", "0.3.0", true),
            ("v0.3.0", "0.3.0", false),
            ("v0.3", "0.3.0", false),
            ("0.3.0.1", "0.3", true),
            ("v2", "1.9.9", true),
            ("V1.2.3", "v1.2.3", false),
            ("v1.2.3-rc1", "1.2.3", false),
            ("v1.2.4-rc1", "1.2.3", true),
            ("junk", "0.3.0", false),
            ("", "0.3.0", false),
            ("v0.3.0", "", true),
            ("v10.0.0", "9.9.9", true),
        ] {
            assert_eq!(version_newer(tag, current), newer, "{tag} vs {current}");
        }
    }

    #[test]
    fn s5_3_a_version_is_never_newer_than_itself() {
        for v in ["v0.3.0", "1", "0.10.0", "v1.2.3.4", "x"] {
            assert!(!version_newer(v, v), "{v}");
        }
    }

    // ------------------------------------------------------------------ S5.4

    #[test]
    fn s5_4_the_program_is_downloaded_next_to_the_running_one() {
        let script = update_script();
        assert!(script.contains(r"$new = 'C:\app\zapret2-easy.exe.new'"));
        assert!(script.contains("-OutFile $new"));
    }

    #[test]
    fn s5_4_a_file_under_100000_bytes_is_refused() {
        assert_eq!(MIN_UPDATE_BYTES, 100_000);
        let script = update_script();
        assert!(script.contains(
            "if ((Get-Item $new).Length -lt 100000) { throw 'The update file is corrupted' }"
        ));
    }

    #[test]
    fn s5_4_the_program_is_replaced_only_after_it_exits() {
        let script = update_script();
        assert!(script.contains("Wait-Process -Id 4242"));
        let helper = pos(&script, "Wait-Process");
        let mv = pos(&script, "Move-Item -Force -LiteralPath");
        let start = pos(&script, "Start-Process -FilePath ''C:");
        assert!(helper < mv && mv < start);
        assert!(
            !script[..pos(&script, "-ArgumentList")].contains("Move-Item"),
            "the move happens only inside the helper"
        );
        assert!(script.trim_end().ends_with("Write-Host 'RESTART'"));
    }

    // ------------------------------------------------------------------ S5.5

    #[test]
    fn s5_5_the_checksum_file_comes_from_the_same_release() {
        let (exe, sums) = urls();
        let script = update_script();
        assert!(script.contains(&format!("-Uri '{sums}'")));
        assert!(script.contains(&format!("-Uri '{exe}'")));
        assert_eq!(
            exe.rsplit_once('/').unwrap().0,
            sums.rsplit_once('/').unwrap().0
        );
    }

    #[test]
    fn s5_5_a_missing_or_different_hash_stops_the_update_before_anything_is_replaced() {
        let script = update_script();
        let missing = pos(
            &script,
            "if (-not $want) { throw 'The checksum of the update is missing' }",
        );
        let differs = pos(
            &script,
            "-ne $want) { throw 'The update checksum does not match' }",
        );
        let helper = pos(&script, "Start-Process -FilePath 'powershell.exe'");
        assert!(missing < differs && differs < helper);
        assert!(script.contains("Get-FileHash -LiteralPath $new -Algorithm SHA256"));
        assert!(script.contains(SUM_LINE));
        assert!(script.contains("-eq 'zapret2-easy.exe'"));
    }

    #[test]
    fn s5_5_a_refusal_removes_the_downloaded_files_and_does_not_restart() {
        let script = update_script();
        let catch = pos(&script, "} catch {");
        let cleanup = pos(
            &script[catch..],
            "Remove-Item -LiteralPath $new, $sums -Force",
        ) + catch;
        let rethrow = pos(&script[cleanup..], "throw") + cleanup;
        let after = pos(&script, "Start-Process -FilePath 'powershell.exe'");
        assert!(catch < cleanup && cleanup < rethrow && rethrow < after);
        assert_eq!(script.matches("Write-Host 'RESTART'").count(), 1);
        assert!(pos(&script, "Write-Host 'RESTART'") > after);
    }

    #[test]
    fn s5_5_the_checksum_file_is_removed_after_a_good_update_too() {
        let script = update_script();
        let ok_path = pos(
            &script,
            "Remove-Item -LiteralPath $sums -Force -ErrorAction SilentlyContinue\nStart-Process",
        );
        assert!(ok_path > pos(&script, "} catch {"));
    }

    // ------------------------------------------------------------------ the repository rule

    #[test]
    fn s5_a_download_address_outside_this_programs_releases_gives_no_script() {
        let (exe, sums) = urls();
        let bad_exe = [
            "https://github.com/other/zapret2-easy/releases/download/v1/zapret2-easy.exe"
                .to_string(),
            "https://example.com/zapret2-easy.exe".to_string(),
            "http://github.com/FlexEbat/zapret2-easy/releases/download/v1/x.exe".to_string(),
            format!("{exe}'; Remove-Item C:\\ -Recurse #"),
            format!("{exe} x"),
            format!("{exe}\n"),
            String::new(),
            "https://github.com/FlexEbat/zapret2-easy-evil/releases/download/v1/x.exe".to_string(),
        ];
        for bad in bad_exe {
            assert_eq!(
                self_update(&bad, &sums, "C:\\a.exe", 1).unwrap_err(),
                ErrorCode::BadAddress,
                "{bad:?}"
            );
            assert_eq!(
                self_update(&exe, &bad, "C:\\a.exe", 1).unwrap_err(),
                ErrorCode::BadAddress,
                "{bad:?}"
            );
        }
        assert!(self_update(&exe, &sums, "C:\\a.exe", 1).is_ok());
    }

    #[test]
    fn s5_the_release_check_asks_for_both_assets_and_only_on_a_button() {
        let check = self_check();
        assert!(check.contains(&format!("repos/{REPO}/releases/latest")));
        assert!(check.contains("-eq 'zapret2-easy.exe'") && check.contains("-eq 'SHA256SUMS'"));
        assert!(
            check.contains(r#"Write-Host ('LATEST|' + $r.tag_name + '|' + $url + '|' + $sums)"#)
        );
        assert_eq!(REPO, "FlexEbat/zapret2-easy");
    }

    #[test]
    fn s5_the_update_scripts_name_no_other_repository() {
        let (exe, sums) = urls();
        for script in [
            self_check(),
            self_update(&exe, &sums, "C:\\a.exe", 1).unwrap(),
        ] {
            assert!(!script.contains("bol-van"));
            assert!(!script.to_lowercase().contains("zapret-win-bundle"));
        }
    }
}
