//! Генераторы команд. Все функции чистые: принимают настройки, возвращают текст скрипта.
//! Источник инструкций: https://denpiligrim.ru/guides/zapret2, официальные репозитории bol-van.

use crate::settings::Settings;

pub const BUNDLE_URL: &str =
    "https://github.com/bol-van/zapret-win-bundle/archive/refs/heads/master.zip";
pub const SERVICE: &str = "winws2";

/// Экранирование строки для одинарных кавычек PowerShell.
pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn dir(s: &Settings) -> String {
    s.install_dir.trim().trim_end_matches(['\\', '/']).to_string()
}

pub fn winws_dir(s: &Settings) -> String {
    format!(r"{}\zapret-winws", dir(s))
}
pub fn winws_exe(s: &Settings) -> String {
    format!(r"{}\winws2.exe", winws_dir(s))
}
pub fn conf_path(s: &Settings) -> String {
    format!(r"{}\guide.conf", winws_dir(s))
}
pub fn hosts_path(s: &Settings) -> String {
    format!(r"{}\guide-hosts.txt", winws_dir(s))
}

const PS_HEAD: &str = "$ErrorActionPreference = 'Stop'\n\
$ProgressPreference = 'SilentlyContinue'\n\
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\n\
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12\n";

fn script(body: &str) -> String {
    format!("{PS_HEAD}{body}")
}

// ---------------------------------------------------------------- Windows

pub fn download(s: &Settings) -> String {
    script(&format!(
        r#"$dir = {dir}
if (-not [Environment]::Is64BitOperatingSystem) {{ throw "Нужна 64-разрядная Windows 10/11" }}
$zip = Join-Path $env:TEMP 'zapret-win-bundle.zip'
$tmp = Join-Path $env:TEMP 'zapret-win-bundle'
Write-Host "Загрузка {url}"
Invoke-WebRequest -UseBasicParsing -Uri {url_q} -OutFile $zip
Write-Host ("Архив получен: {{0:N1}} МБ" -f ((Get-Item $zip).Length / 1MB))
if (Test-Path $tmp) {{ Remove-Item $tmp -Recurse -Force }}
Expand-Archive -Path $zip -DestinationPath $tmp -Force
$src = (Get-ChildItem $tmp -Directory | Select-Object -First 1).FullName
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Copy-Item -Path (Join-Path $src '*') -Destination $dir -Recurse -Force
Remove-Item $zip -Force
Remove-Item $tmp -Recurse -Force
Write-Host "Проверка файлов в $dir"
$need = @('zapret-winws\winws2.exe', 'zapret-winws\WinDivert64.sys', 'zapret-winws\WinDivert.dll',
          'zapret-winws\lua\zapret-lib.lua', 'zapret-winws\lua\zapret-antidpi.lua',
          'blockcheck\blockcheck2.cmd', 'cygwin\bin\bash.exe')
$bad = 0
foreach ($f in $need) {{
  $p = Join-Path $dir $f
  if (Test-Path $p) {{
    $h = (Get-FileHash $p -Algorithm SHA256).Hash.Substring(0, 16)
    Write-Host ("  ok   {{0}}  sha256:{{1}}" -f $f, $h)
  }} else {{ Write-Host "  нет  $f"; $bad++ }}
}}
if ($bad -gt 0) {{ throw "Не хватает файлов: $bad" }}
Write-Host "Готово. Комплект установлен в $dir"
"#,
        dir = ps_quote(&dir(s)),
        url = BUNDLE_URL,
        url_q = ps_quote(BUNDLE_URL),
    ))
}

pub fn blockcheck(s: &Settings) -> String {
    let domains: Vec<&str> = s.domains.split_whitespace().collect();
    let domains = if domains.is_empty() { "rutracker.org".to_string() } else { domains.join(" ") };
    script(&format!(
        r#"$root = {dir}
$bash = Join-Path $root 'cygwin\bin\bash.exe'
$workDir = Join-Path $root 'blockcheck\zapret2'
if (-not (Test-Path $bash)) {{ throw "Не найден cygwin\bin\bash.exe. Сначала скачайте комплект." }}
if (-not (Test-Path (Join-Path $workDir 'blockcheck2.sh'))) {{ throw "Не найден blockcheck2.sh. Сначала скачайте комплект." }}
Get-Process winws2 -ErrorAction SilentlyContinue | Stop-Process -Force
$oldPath = $env:PATH
$oldDomains = $env:DOMAINS
$oldLoc = Get-Location
$ErrorActionPreference = 'Continue'
try {{
  $env:DOMAINS = {domains}
  $env:PATH = (@(
    (Join-Path $root 'cygwin\usr\local\bin'),
    (Join-Path $root 'cygwin\bin'),
    "$env:SystemRoot\System32",
    "$env:SystemRoot",
    "$env:SystemRoot\System32\Wbem"
  ) -join ';')
  $env:BATCH = '1'
  $env:IPVS = '4'
  $env:ENABLE_HTTP = '0'
  $env:ENABLE_HTTPS_TLS12 = '{tls}'
  $env:ENABLE_HTTPS_TLS13 = '{tls}'
  $env:ENABLE_HTTP3 = '{quic}'
  $env:SCANLEVEL = '{level}'
  $env:REPEATS = '1'
  Set-Location $workDir
  Write-Host "blockcheck2: $env:DOMAINS (уровень $env:SCANLEVEL)"
  & $bash -c './blockcheck2.sh' 2>&1 | ForEach-Object {{ "$_" }}
}} finally {{
  $env:PATH = $oldPath
  $env:DOMAINS = $oldDomains
  Set-Location $oldLoc
}}
"#,
        dir = ps_quote(&dir(s)),
        domains = ps_quote(&domains),
        tls = u8::from(s.test_tls12),
        quic = u8::from(s.test_http3),
        level = s.scan_key(),
    ))
}

/// Разбивает строку аргументов на отдельные аргументы (кавычки учитываются).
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
    args.iter().any(|a| a == name || a.starts_with(&format!("{name}=")))
}

/// Содержимое guide.conf для `winws2.exe @guide.conf` (по одному аргументу на строку)
/// и содержимое guide-hosts.txt. Если стратегий нет, возвращается None.
pub fn build_conf(s: &Settings) -> Option<(String, String)> {
    let tls = split_args(&s.tls_strategy);
    let quic = split_args(&s.quic_strategy);
    if tls.is_empty() && quic.is_empty() {
        return None;
    }
    let wd = winws_dir(s);
    let hosts = hosts_path(s);
    let hostlist = s.use_hostlist && !s.hosts.trim().is_empty();

    let mut l: Vec<String> = Vec::new();
    if !tls.is_empty() {
        l.push("--wf-tcp-out=443".into());
    }
    if !quic.is_empty() {
        l.push("--wf-udp-out=443".into());
    }
    l.push(format!(r"--lua-init=@{wd}\lua\zapret-lib.lua"));
    l.push(format!(r"--lua-init=@{wd}\lua\zapret-antidpi.lua"));

    let profile = |filters: &[&str], args: &[String], payload: &str, l: &mut Vec<String>| {
        for f in filters {
            l.push((*f).into());
        }
        if hostlist {
            l.push(format!("--hostlist={hosts}"));
        }
        if !has_opt(args, "--payload") {
            l.push(format!("--payload={payload}"));
        }
        l.extend(args.iter().cloned());
    };

    let mut first = true;
    if !tls.is_empty() {
        profile(&["--filter-tcp=443", "--filter-l7=tls"], &tls, "tls_client_hello", &mut l);
        first = false;
    }
    if !quic.is_empty() {
        if !first {
            l.push("--new".into());
        }
        profile(&["--filter-udp=443", "--filter-l7=quic"], &quic, "quic_initial", &mut l);
    }

    let mut conf = l.join("\r\n");
    conf.push_str("\r\n");
    let list = s
        .hosts
        .lines()
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("\r\n");
    Some((conf, format!("{list}\r\n")))
}

pub fn service_install(s: &Settings) -> String {
    script(&format!(
        r#"$exe = {exe}
$conf = {conf}
if (-not (Test-Path $conf)) {{ throw "Нет guide.conf. Сначала сохраните конфигурацию." }}
if (Get-Service -Name '{svc}' -ErrorAction SilentlyContinue) {{
  Write-Host "Служба {svc} уже есть, пересоздаём"
  Stop-Service -Name '{svc}' -Force -ErrorAction SilentlyContinue
  sc.exe delete '{svc}' | Out-Null
  Start-Sleep -Seconds 1
}}
$bin = '"' + $exe + '" @"' + $conf + '"'
New-Service -Name '{svc}' -BinaryPathName $bin -DisplayName 'zapret2 DPI bypass' -StartupType Automatic | Out-Null
sc.exe description '{svc}' 'zapret2 DPI bypass software' | Out-Null
Start-Service -Name '{svc}'
Get-Service -Name '{svc}' | Format-Table Name, Status, StartType -AutoSize | Out-String | Write-Host
Write-Host "Служба установлена и запущена"
"#,
        exe = ps_quote(&winws_exe(s)),
        conf = ps_quote(&conf_path(s)),
        svc = SERVICE,
    ))
}

pub fn service_start() -> String {
    script(&format!("Start-Service -Name '{SERVICE}'\nWrite-Host 'Служба запущена'\n"))
}

pub fn service_stop() -> String {
    script(&format!(
        "Stop-Service -Name '{SERVICE}' -Force\nWrite-Host 'Служба остановлена. Автозапуск сохранён'\n"
    ))
}

pub fn service_autostart(enabled: bool) -> String {
    let mode = if enabled { "Automatic" } else { "Manual" };
    script(&format!(
        "Set-Service -Name '{SERVICE}' -StartupType {mode}\nWrite-Host 'Тип запуска: {mode}'\n"
    ))
}

pub fn update(s: &Settings) -> String {
    script(&format!(
        r#"$dir = {dir}
$zip = Join-Path $env:TEMP 'zapret-win-bundle-new.zip'
$tmp = Join-Path $env:TEMP 'zapret-win-bundle-new'
if (-not (Test-Path (Join-Path $dir 'zapret-winws\winws2.exe'))) {{ throw "Zapret 2 ещё не установлен" }}
Write-Host "Загрузка свежего комплекта"
Invoke-WebRequest -UseBasicParsing -Uri {url} -OutFile $zip
if (Test-Path $tmp) {{ Remove-Item $tmp -Recurse -Force }}
Expand-Archive -Path $zip -DestinationPath $tmp -Force
$src = (Get-ChildItem $tmp -Directory | Select-Object -First 1).FullName
Write-Host "Сравнение файлов"
$changed = 0
Get-ChildItem $src -Recurse -File | ForEach-Object {{
  $rel = $_.FullName.Substring($src.Length).TrimStart('\')
  $cur = Join-Path $dir $rel
  if (-not (Test-Path $cur) -or (Get-FileHash $cur).Hash -ne (Get-FileHash $_.FullName).Hash) {{ $changed++ }}
}}
if ($changed -eq 0) {{
  Write-Host "Установлена актуальная версия, обновление не требуется"
}} else {{
  Write-Host "Изменённых файлов: $changed"
  $svc = Get-Service -Name '{svc}' -ErrorAction SilentlyContinue
  $wasRunning = $svc -and $svc.Status -eq 'Running'
  if ($wasRunning) {{ Stop-Service -Name '{svc}' -Force }}
  Get-Process winws2 -ErrorAction SilentlyContinue | Stop-Process -Force
  $bak = Join-Path $dir ('backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
  Copy-Item -Path (Join-Path $dir 'zapret-winws') -Destination $bak -Recurse -Force
  Write-Host "Резервная копия: $bak"
  Copy-Item -Path (Join-Path $src '*') -Destination $dir -Recurse -Force
  if ($wasRunning) {{ Start-Service -Name '{svc}'; Write-Host 'Служба запущена снова' }}
  Write-Host "Обновление завершено. guide.conf и список доменов сохранены"
}}
Remove-Item $zip -Force -ErrorAction SilentlyContinue
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
"#,
        dir = ps_quote(&dir(s)),
        url = ps_quote(BUNDLE_URL),
        svc = SERVICE,
    ))
}

pub fn uninstall(s: &Settings) -> String {
    let mut b = format!(
        r#"if (Get-Service -Name '{svc}' -ErrorAction SilentlyContinue) {{
  Stop-Service -Name '{svc}' -Force -ErrorAction SilentlyContinue
  sc.exe delete '{svc}' | Out-Null
  if (Get-Service -Name '{svc}' -ErrorAction SilentlyContinue) {{ Write-Host "Ошибка: не удалось удалить службу. Перезагрузите Windows и повторите" }}
  else {{ Write-Host "Служба {svc} удалена" }}
}} else {{ Write-Host "Службы {svc} нет" }}
Get-Process winws2 -ErrorAction SilentlyContinue | Stop-Process -Force
"#,
        svc = SERVICE
    );
    if s.remove_windivert {
        b.push_str(&format!(
            "$wd = Join-Path {} 'windivert_delete.cmd'\nif (Test-Path $wd) {{ & cmd.exe /c $wd | Out-Host }} else {{ sc.exe stop windivert | Out-Null; sc.exe delete windivert | Out-Null }}\nWrite-Host 'Драйвер WinDivert удалён'\n",
            ps_quote(&winws_dir(s))
        ));
    }
    if s.remove_files {
        b.push_str(&format!(
            "Remove-Item -Path {} -Recurse -Force -ErrorAction Stop\nWrite-Host 'Папка установки удалена'\n",
            ps_quote(&dir(s))
        ));
    }
    b.push_str("Write-Host 'Готово'\n");
    script(&b)
}

pub fn probe(s: &Settings) -> String {
    script(&format!(
        r#"$e = Test-Path {exe}
$c = Test-Path {conf}
$svc = Get-Service -Name '{svc}' -ErrorAction SilentlyContinue
$st = if ($svc) {{ $svc.Status.ToString() }} else {{ 'None' }}
Write-Output "installed=$e;conf=$c;service=$st"
"#,
        exe = ps_quote(&winws_exe(s)),
        conf = ps_quote(&conf_path(s)),
        svc = SERVICE,
    ))
}

// ---------------------------------------------------------------- новые сценарии

pub const REPO: &str = "FlexEbat/zapret2-easy";

/// Проверка доступности сайтов через curl.exe (есть в Windows 10/11).
pub fn site_check(domains: &[String]) -> String {
    let list = domains.iter().map(|d| ps_quote(d)).collect::<Vec<_>>().join(", ");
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

/// Сбор диагностики в файл в «Документах». Журнал приложения читается из `log_file`.
pub fn diagnostics(s: &Settings, log_file: &str) -> String {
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

/// Запрос последнего релиза программы на GitHub.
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

/// Скачивает новую версию рядом с текущим exe и перезапускает программу после выхода.
pub fn self_update(url: &str, exe: &str, pid: u32) -> String {
    let new = format!("{exe}.new");
    let helper = format!(
        "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1; Move-Item -Force -LiteralPath {new} -Destination {exe}; Start-Process -FilePath {exe}",
        new = ps_quote(&new),
        exe = ps_quote(exe),
    );
    script(
        &r#"Write-Host 'Загрузка новой версии'
Invoke-WebRequest -UseBasicParsing -Uri __URL__ -OutFile __NEW__
if ((Get-Item __NEW__).Length -lt 100000) { throw 'Файл обновления повреждён' }
Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', __HELPER__
Write-Host 'RESTART'
"#
        .replace("__URL__", &ps_quote(url))
        .replace("__NEW__", &ps_quote(&new))
        .replace("__HELPER__", &ps_quote(&helper)),
    )
}

/// Скачивает текстовый список доменов по ссылке.
pub fn import_url(url: &str) -> String {
    script(
        &r#"$c = (Invoke-WebRequest -UseBasicParsing -Uri __URL__).Content
foreach ($l in ($c -split "`n")) { Write-Host ('LIST|' + $l.Trim()) }
"#
        .replace("__URL__", &ps_quote(url)),
    )
}

/// Аргументы ssh.exe для неинтерактивного запуска скрипта на роутере.
pub fn ssh_args(s: &Settings) -> Vec<String> {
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

fn ow_dir(s: &Settings) -> String {
    format!("/tmp/zapret2-{}", s.ow_version.trim())
}
fn ow_url(s: &Settings) -> String {
    let v = s.ow_version.trim();
    format!("https://github.com/bol-van/zapret2/releases/download/{v}/zapret2-{v}-openwrt-embedded.tar.gz")
}

pub fn ow_ssh(s: &Settings) -> String {
    format!("ssh -p {} root@{}", s.ow_port.trim(), s.ow_host.trim())
}

pub fn ow_download(s: &Settings) -> String {
    format!(
        "(opkg update && opkg install curl ca-bundle) >/dev/null 2>&1 || apk add curl ca-bundle\n\
cd /tmp && curl -fL -o zapret2.tar.gz {url} && tar -xzf zapret2.tar.gz\n\
ls {dir}\n",
        url = ow_url(s),
        dir = ow_dir(s)
    )
}

pub fn ow_blockcheck(s: &Settings) -> String {
    let domains: Vec<&str> = s.domains.split_whitespace().collect();
    let domains = if domains.is_empty() { "rutracker.org".to_string() } else { domains.join(" ") };
    format!(
        "cd {dir}\nBATCH=1 DOMAINS=\"{domains}\" IPVS=4 ENABLE_HTTP=0 ENABLE_HTTPS_TLS12={tls} ENABLE_HTTP3={quic} SCANLEVEL={level} sh blockcheck2.sh\n",
        dir = ow_dir(s),
        tls = u8::from(s.test_tls12),
        quic = u8::from(s.test_http3),
        level = s.scan_key(),
    )
}

pub fn ow_install(s: &Settings) -> String {
    let tls = split_args(&s.tls_strategy).join(" ");
    let quic = split_args(&s.quic_strategy).join(" ");
    let hostlist = s.use_hostlist && !s.hosts.trim().is_empty();
    let mut opt = String::new();
    if !tls.is_empty() {
        opt.push_str(&format!(
            "--filter-tcp=443 --filter-l7=tls {}{tls}\n",
            if hostlist { "<HOSTLIST> " } else { "" }
        ));
    }
    if !quic.is_empty() {
        if !opt.is_empty() {
            opt.push_str("--new\n");
        }
        opt.push_str(&format!(
            "--filter-udp=443 --filter-l7=quic {}{quic}\n",
            if hostlist { "<HOSTLIST_NOAUTO> " } else { "" }
        ));
    }
    let hosts = s.hosts.lines().map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
    let mut out = format!("cd {}\ncp -n config.default config\n", ow_dir(s));
    if hostlist {
        out.push_str(&format!("cat > ipset/zapret-hosts-user.txt <<'EOF'\n{hosts}\nEOF\n"));
    }
    out.push_str(&format!(
        "cat >> config <<'EOF'\nNFQWS2_ENABLE=1\nNFQWS2_PORTS_TCP=443\nNFQWS2_PORTS_UDP=443\nOPENWRT_LAN=\"{lan}\"\nMODE_FILTER={mode}\nNFQWS2_OPT=\"\n{opt}\"\nEOF\nsh install_easy.sh\n",
        lan = s.ow_lan.trim(),
        mode = if hostlist { "hostlist" } else { "none" },
    ));
    out
}

pub fn ow_service(action: &str) -> String {
    format!("/etc/init.d/zapret2 {action}\n")
}

pub fn ow_update(s: &Settings) -> String {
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

    fn st() -> Settings {
        let mut s = Settings::default();
        s.tls_strategy = "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld".into();
        s.quic_strategy = "--lua-desync=fake:blob=fake_default_quic:repeats=6".into();
        s
    }

    #[test]
    fn split() {
        assert_eq!(split_args(r#"--a=1 "--b=x y" '--c=z'"#), vec!["--a=1", "--b=x y", "--c=z"]);
    }

    #[test]
    fn conf_layout() {
        let (conf, hosts) = build_conf(&st()).unwrap();
        let lines: Vec<&str> = conf.lines().collect();
        assert_eq!(lines[0], "--wf-tcp-out=443");
        assert_eq!(lines[1], "--wf-udp-out=443");
        assert!(conf.contains("--filter-tcp=443"));
        assert!(conf.contains("--new"));
        assert!(conf.contains("--payload=quic_initial"), "QUIC payload added when missing");
        assert_eq!(conf.matches("--payload=tls_client_hello").count(), 1, "payload not duplicated");
        assert!(hosts.starts_with("youtube.com\r\n"));
    }

    #[test]
    fn conf_empty() {
        let mut s = st();
        s.tls_strategy.clear();
        s.quic_strategy.clear();
        assert!(build_conf(&s).is_none());
    }

    #[test]
    fn new_scripts() {
        let s = st();
        let c = site_check(&["a.com".to_string(), "b'c.com".to_string()]);
        assert!(c.contains("'a.com', 'b''c.com'") && c.contains("CHECK|"));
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
        let t = ow_install(&st());
        assert!(t.contains("MODE_FILTER=hostlist"));
        assert!(t.contains("<HOSTLIST>"));
        assert!(t.contains("sh install_easy.sh"));
    }
}
