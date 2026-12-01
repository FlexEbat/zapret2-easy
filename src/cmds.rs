//! Command generators. Every function is pure: it takes settings and returns the script text.
//! Instruction source: https://denpiligrim.ru/guides/zapret2 and the official bol-van repositories.

use crate::settings::AppSettings;

pub const SERVICE: &str = "winws2";

/// Escapes a string for PowerShell single quotes.
pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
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

const DL_BODY: &str = r#"function Get-LatestTag {
  try {
    $r = Invoke-RestMethod -Headers @{ 'User-Agent' = 'zapret2-easy' } -Uri 'https://api.github.com/repos/bol-van/zapret2/releases/latest'
    return $r.tag_name
  } catch {
    $req = [Net.HttpWebRequest]::Create('https://github.com/bol-van/zapret2/releases/latest')
    $req.AllowAutoRedirect = $false
    $req.UserAgent = 'zapret2-easy'
    $resp = $req.GetResponse()
    $loc = $resp.Headers['Location']
    $resp.Close()
    return ($loc -split '/')[-1]
  }
}
$dir = __DIR__
if (-not [Environment]::Is64BitOperatingSystem) { throw 'A 64-bit Windows 10/11' }
$tag = Get-LatestTag
if (-not $tag) { throw 'Could not determine the zapret2 version' }
Write-Host "Downloading zapret2 $tag"
$tmp = Join-Path $env:TEMP ('zapret2-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
  $base = "https://github.com/bol-van/zapret2/releases/download/$tag"
  $zip = Join-Path $tmp 'release.zip'
  Invoke-WebRequest -UseBasicParsing -Uri "$base/zapret2-$tag.zip" -OutFile $zip
  Invoke-WebRequest -UseBasicParsing -Uri "$base/sha256sum.txt" -OutFile (Join-Path $tmp 'sha256sum.txt')
  Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp 'x') -Force
  $src = (Get-ChildItem (Join-Path $tmp 'x') -Directory | Select-Object -First 1).FullName
  Write-Host 'Verifying checksums'
  $bad = 0
  $n = 0
  foreach ($line in Get-Content (Join-Path $tmp 'sha256sum.txt')) {
    if ($line -notmatch '^([0-9a-fA-F]{64})\s+\*?(.+)$') { continue }
    $hash = $Matches[1].ToLower()
    $rel = ($Matches[2].Trim()) -replace '^[^/\\]+[/\\]', ''
    $p = Join-Path $src $rel
    if (Test-Path -LiteralPath $p -PathType Leaf) {
      $n++
      if ((Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLower() -ne $hash) { Write-Host "  mismatch  $rel"; $bad++ }
    }
  }
  Write-Host "Files verified: $n"
  if ($n -eq 0) { throw 'Could not verify the checksums' }
  if ($bad -gt 0) { throw "Checksums do not match: $bad" }
  $need = @('binaries\windows-x86_64\winws2.exe', 'binaries\windows-x86_64\WinDivert64.sys', 'binaries\windows-x86_64\WinDivert.dll',
            'binaries\windows-x86_64\cygwin1.dll', 'lua\zapret-lib.lua', 'lua\zapret-antidpi.lua')
  foreach ($f in $need) { if (-not (Test-Path (Join-Path $src $f))) { throw "Not found: $f" } }
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  Copy-Item -Path (Join-Path $src '*') -Destination $dir -Recurse -Force
  Set-Content -Path (Join-Path $dir '.version') -Value $tag -Encoding ASCII
} finally {
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "Done. zapret2 $tag installed in $dir"
"#;

pub fn download(s: &AppSettings) -> String {
    script(&DL_BODY.replace("__DIR__", &ps_quote(&dir(s))))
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

pub fn service_install(s: &AppSettings) -> String {
    script(&format!(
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
    ))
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

const UP_BODY: &str = r#"function Get-LatestTag {
  try {
    $r = Invoke-RestMethod -Headers @{ 'User-Agent' = 'zapret2-easy' } -Uri 'https://api.github.com/repos/bol-van/zapret2/releases/latest'
    return $r.tag_name
  } catch {
    $req = [Net.HttpWebRequest]::Create('https://github.com/bol-van/zapret2/releases/latest')
    $req.AllowAutoRedirect = $false
    $req.UserAgent = 'zapret2-easy'
    $resp = $req.GetResponse()
    $loc = $resp.Headers['Location']
    $resp.Close()
    return ($loc -split '/')[-1]
  }
}
$dir = __DIR__
if (-not (Test-Path (Join-Path $dir 'binaries\windows-x86_64\winws2.exe'))) { throw 'Zapret 2 is not installed yet' }
$tag = Get-LatestTag
if (-not $tag) { throw 'Could not determine the zapret2 version' }
$verFile = Join-Path $dir '.version'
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
  Write-Host 'Verifying checksums'
  $bad = 0
  $n = 0
  foreach ($line in Get-Content (Join-Path $tmp 'sha256sum.txt')) {
    if ($line -notmatch '^([0-9a-fA-F]{64})\s+\*?(.+)$') { continue }
    $hash = $Matches[1].ToLower()
    $rel = ($Matches[2].Trim()) -replace '^[^/\\]+[/\\]', ''
    $p = Join-Path $src $rel
    if (Test-Path -LiteralPath $p -PathType Leaf) {
      $n++
      if ((Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLower() -ne $hash) { Write-Host "  mismatch  $rel"; $bad++ }
    }
  }
  Write-Host "Files verified: $n"
  if ($n -eq 0) { throw 'Could not verify the checksums' }
  if ($bad -gt 0) { throw "Checksums do not match: $bad" }
  $need = @('binaries\windows-x86_64\winws2.exe', 'binaries\windows-x86_64\WinDivert64.sys', 'binaries\windows-x86_64\WinDivert.dll',
            'binaries\windows-x86_64\cygwin1.dll', 'lua\zapret-lib.lua', 'lua\zapret-antidpi.lua')
  foreach ($f in $need) { if (-not (Test-Path (Join-Path $src $f))) { throw "Not found: $f" } }
  $svc = Get-Service -Name 'winws2' -ErrorAction SilentlyContinue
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

pub fn update(s: &AppSettings) -> String {
    script(&UP_BODY.replace("__DIR__", &ps_quote(&dir(s))))
}

pub fn uninstall(s: &AppSettings) -> String {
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
    script(&b)
}

pub fn probe(s: &AppSettings) -> String {
    script(&format!(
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
    ))
}

// ---------------------------------------------------------------- newer scripts

pub const REPO: &str = "FlexEbat/zapret2-easy";

/// Checks site availability with curl.exe (present in Windows 10 and 11).
pub fn site_check(domains: &[String]) -> String {
    let list = domains
        .iter()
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

/// Collects diagnostics into a file in Documents. The application log is read from `log_file`.
pub fn diagnostics(s: &AppSettings, log_file: &str) -> String {
    script(
        &r#"$out = Join-Path ([Environment]::GetFolderPath('MyDocuments')) ('zapret2-easy-diagnostics-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.txt')
$sb = New-Object System.Text.StringBuilder
function Add([string]$t) { [void]$sb.AppendLine($t) }
function Section([string]$t) { Add ''; Add ('== ' + $t) }
Add 'zapret2-easy __VER__'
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
  Write-Host ('LATEST|' + $r.tag_name + '|' + $url)
} catch {
  Write-Host 'LATEST|none|'
}
"#
        .replace("__REPO__", REPO),
    )
}

/// Downloads the new version next to the current exe and restarts the program after exit.
pub fn self_update(url: &str, exe: &str, pid: u32) -> String {
    let new = format!("{exe}.new");
    let helper = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1; Move-Item -Force -LiteralPath {new} -Destination {exe}; Start-Process -FilePath {exe}",
        new = ps_quote(&new),
        exe = ps_quote(exe),
    );
    script(
        &r#"Write-Host 'Downloading the new version'
Invoke-WebRequest -UseBasicParsing -Uri __URL__ -OutFile __NEW__
if ((Get-Item __NEW__).Length -lt 100000) { throw 'The update file is corrupted' }
Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', __HELPER__
Write-Host 'RESTART'
"#
        .replace("__URL__", &ps_quote(url))
        .replace("__NEW__", &ps_quote(&new))
        .replace("__HELPER__", &ps_quote(&helper)),
    )
}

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
        assert!(download(&s).contains("sha256sum.txt") && download(&s).contains("bol-van/zapret2"));
        assert!(
            !download(&s).contains("zapret-win-bundle"),
            "only the zapret2 repository is used"
        );
        assert!(update(&s).contains(".version") && probe(&s).contains("version="));
        assert!(diagnostics(&s, "x.log").contains("DIAG|"));
        let u = self_update("https://x/y.exe", r"C:\app\z.exe", 42);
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
        ("download", download(&s)),
        ("probe", probe(&s)),
        ("diagnostics", diagnostics(&s, "x.log")),
        ("service-install", service_install(&s)),
        ("service-start", service_start()),
        ("service-stop", service_stop()),
        ("service-autostart-on", service_autostart(true)),
        ("service-autostart-off", service_autostart(false)),
        ("update", update(&s)),
        ("uninstall", uninstall(&s)),
        (
            "site-check",
            site_check(&["example.com".to_string(), "example.org".to_string()]),
        ),
        ("self-check", self_check()),
        (
            "self-update",
            self_update("https://example.com/a.exe", "C:\\a.exe", 1),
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
