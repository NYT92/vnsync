use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocaleProfileInfo {
    pub name: String,
    pub guid: String,
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocaleEmulatorStatus {
    pub available: bool,
    /// "locale_remulator", "locale_emulator", "env_only" (Linux/macOS), or "none".
    pub tool_kind: String,
    pub executable_path: String,
    pub managed: bool,
    pub platform: String,
    pub profiles: Vec<LocaleProfileInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocaleToolKind {
    LocaleRemulator,
    LocaleEmulator,
}

impl LocaleToolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            LocaleToolKind::LocaleRemulator => "locale_remulator",
            LocaleToolKind::LocaleEmulator => "locale_emulator",
        }
    }

    pub fn config_filename(&self) -> &'static str {
        match self {
            LocaleToolKind::LocaleRemulator => "LRConfig.xml",
            LocaleToolKind::LocaleEmulator => "LEConfig.xml",
        }
    }
}

struct LocalePreset {
    code: &'static str,
    unix_locale: &'static str,
    name: &'static str,
    guid: &'static str,
    code_page: u32,
    lcid: u32,
    timezone: &'static str,
    bias: i32,
}

const PRESETS: &[LocalePreset] = &[
    LocalePreset {
        code: "ja-JP",
        unix_locale: "ja_JP.UTF-8",
        name: "Run in Japanese",
        guid: "11111111-4a50-4000-8000-000000000932",
        code_page: 932,
        lcid: 1041,
        timezone: "Tokyo Standard Time",
        bias: 540,
    },
    LocalePreset {
        code: "zh-CN",
        unix_locale: "zh_CN.UTF-8",
        name: "Run in Chinese (Simplified)",
        guid: "11111111-434e-4000-8000-000000000936",
        code_page: 936,
        lcid: 2052,
        timezone: "China Standard Time",
        bias: 480,
    },
    LocalePreset {
        code: "zh-TW",
        unix_locale: "zh_TW.UTF-8",
        name: "Run in Chinese (Traditional)",
        guid: "11111111-5457-4000-8000-000000000950",
        code_page: 950,
        lcid: 1028,
        timezone: "Taipei Standard Time",
        bias: 480,
    },
    LocalePreset {
        code: "ko-KR",
        unix_locale: "ko_KR.UTF-8",
        name: "Run in Korean",
        guid: "11111111-4b52-4000-8000-000000000949",
        code_page: 949,
        lcid: 1042,
        timezone: "Korea Standard Time",
        bias: 540,
    },
];

fn find_preset(code: &str) -> Option<&'static LocalePreset> {
    PRESETS
        .iter()
        .find(|p| p.code.eq_ignore_ascii_case(code.trim()))
}

pub fn current_platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn classify_tool_path(path: &Path) -> Option<LocaleToolKind> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name == "lrproc.exe" {
        Some(LocaleToolKind::LocaleRemulator)
    } else if name == "leproc.exe" {
        Some(LocaleToolKind::LocaleEmulator)
    } else {
        None
    }
}

/// Resolves a user-provided path (either the `.exe` itself or its parent folder).
fn resolve_candidate_path(path: &Path) -> Option<(PathBuf, LocaleToolKind)> {
    if path.is_file() {
        let kind = classify_tool_path(path)?;
        return Some((path.to_path_buf(), kind));
    }
    if path.is_dir() {
        for (exe_name, kind) in [
            ("LRProc.exe", LocaleToolKind::LocaleRemulator),
            ("LEProc.exe", LocaleToolKind::LocaleEmulator),
        ] {
            let direct = path.join(exe_name);
            if direct.is_file() {
                return Some((direct, kind));
            }
        }
        // Check one subdirectory deep (common when extracting a release zip).
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let sub = entry.path();
                if sub.is_dir() {
                    for (exe_name, kind) in [
                        ("LRProc.exe", LocaleToolKind::LocaleRemulator),
                        ("LEProc.exe", LocaleToolKind::LocaleEmulator),
                    ] {
                        let nested = sub.join(exe_name);
                        if nested.is_file() {
                            return Some((nested, kind));
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn managed_lr_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("locale-remulator")
}

/// Finds a locale emulator executable on Windows:
/// 1. User-configured path
/// 2. Managed Locale Remulator in `app_data_dir/locale-remulator`
/// 3. Common install locations and PATH
pub fn find_locale_tool(
    configured_path: &str,
    app_data_dir: &Path,
) -> Option<(PathBuf, LocaleToolKind, bool)> {
    let trimmed = configured_path.trim();
    if !trimmed.is_empty() {
        if let Some((exe, kind)) = resolve_candidate_path(Path::new(trimmed)) {
            let managed = exe.starts_with(managed_lr_dir(app_data_dir));
            return Some((exe, kind, managed));
        }
    }

    let managed_dir = managed_lr_dir(app_data_dir);
    if let Some((exe, kind)) = resolve_candidate_path(&managed_dir) {
        return Some((exe, kind, true));
    }

    let mut search_dirs: Vec<PathBuf> = Vec::new();
    for env_key in ["LOCALAPPDATA", "APPDATA", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(env_key) {
            let p = PathBuf::from(base);
            search_dirs.push(p.join("Locale_Remulator"));
            search_dirs.push(p.join("Locale Remulator"));
            search_dirs.push(p.join("Locale Emulator"));
            search_dirs.push(p.join("LocaleEmulator"));
        }
    }
    search_dirs.push(PathBuf::from(r"C:\Locale_Remulator"));
    search_dirs.push(PathBuf::from(r"C:\Locale Remulator"));
    search_dirs.push(PathBuf::from(r"C:\Locale Emulator"));
    search_dirs.push(PathBuf::from(r"C:\LocaleEmulator"));

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            search_dirs.push(dir);
        }
    }

    for dir in search_dirs {
        if let Some((exe, kind)) = resolve_candidate_path(&dir) {
            return Some((exe, kind, false));
        }
    }

    None
}

pub fn get_locale_emulator_status(
    configured_path: &str,
    app_data_dir: &Path,
) -> LocaleEmulatorStatus {
    let platform = current_platform().to_string();
    if !cfg!(windows) {
        return LocaleEmulatorStatus {
            available: true,
            tool_kind: "env_only".to_string(),
            executable_path: String::new(),
            managed: false,
            platform,
            profiles: Vec::new(),
        };
    }

    match find_locale_tool(configured_path, app_data_dir) {
        Some((exe, kind, managed)) => {
            let profiles = exe
                .parent()
                .map(|dir| dir.join(kind.config_filename()))
                .and_then(|cfg| fs::read_to_string(cfg).ok())
                .map(|xml| parse_profiles_xml(&xml))
                .unwrap_or_default();
            LocaleEmulatorStatus {
                available: true,
                tool_kind: kind.as_str().to_string(),
                executable_path: exe.to_string_lossy().to_string(),
                managed,
                platform,
                profiles,
            }
        }
        None => LocaleEmulatorStatus {
            available: false,
            tool_kind: "none".to_string(),
            executable_path: String::new(),
            managed: false,
            platform,
            profiles: Vec::new(),
        },
    }
}

/// Parses `<Profile Name="..." Guid="...">...<Location>...</Location>...</Profile>`
/// entries from `LRConfig.xml` or `LEConfig.xml`.
pub fn parse_profiles_xml(xml: &str) -> Vec<LocaleProfileInfo> {
    let mut profiles = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<Profile") {
        let after_kw = &rest[start + "<Profile".len()..];
        let is_profile_tag = after_kw
            .chars()
            .next()
            .map(|c| c.is_ascii_whitespace() || c == '>')
            .unwrap_or(false);
        if !is_profile_tag {
            rest = after_kw;
            continue;
        }
        rest = &rest[start..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let open_tag = &rest[..tag_end];
        let after_open = &rest[tag_end + 1..];
        let Some(close_idx) = after_open.find("</Profile>") else {
            break;
        };
        let body = &after_open[..close_idx];
        rest = &after_open[close_idx + "</Profile>".len()..];

        let guid = extract_xml_attr(open_tag, "Guid").unwrap_or_default();
        if guid.is_empty() {
            continue;
        }
        let name = extract_xml_attr(open_tag, "Name").unwrap_or_else(|| guid.clone());
        let location = extract_xml_tag(body, "Location").unwrap_or_default();
        profiles.push(LocaleProfileInfo {
            name,
            guid,
            location,
        });
    }
    profiles
}

fn extract_xml_attr(tag: &str, attr_name: &str) -> Option<String> {
    let lower_tag = tag.to_ascii_lowercase();
    let needle = format!("{}=", attr_name.to_ascii_lowercase());
    let idx = lower_tag.find(&needle)?;
    let after = &tag[idx + needle.len()..];
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let val_start = 1;
    let end = after[val_start..].find(quote)?;
    Some(after[val_start..val_start + end].trim().to_string())
}

fn extract_xml_tag(body: &str, tag_name: &str) -> Option<String> {
    let open = format!("<{}>", tag_name);
    let close = format!("</{}>", tag_name);
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&close)?;
    Some(body[start..start + end].trim().to_string())
}

fn build_lr_profile_xml(preset: &LocalePreset) -> String {
    format!(
        "    <Profile Name=\"{}\" Guid=\"{}\">\n\
         \x20     <Location>{}</Location>\n\
         \x20     <CodePage>{}</CodePage>\n\
         \x20     <LCID>{}</LCID>\n\
         \x20     <TimeZone>{}</TimeZone>\n\
         \x20     <Bias>{}</Bias>\n\
         \x20     <RunAsAdmin>false</RunAsAdmin>\n\
         \x20     <HookIME>false</HookIME>\n\
         \x20     <HookLCID>true</HookLCID>\n\
         \x20   </Profile>",
        preset.name,
        preset.guid,
        preset.code,
        preset.code_page,
        preset.lcid,
        preset.timezone,
        preset.bias
    )
}

/// Ensures `LRConfig.xml` contains a profile for `preset`, returning its GUID.
fn ensure_lr_profile(config_path: &Path, preset: &LocalePreset) -> Result<String, String> {
    let existing_xml = fs::read_to_string(config_path).unwrap_or_default();
    if let Some(found) = parse_profiles_xml(&existing_xml)
        .into_iter()
        .find(|p| p.location.eq_ignore_ascii_case(preset.code))
    {
        return Ok(found.guid);
    }

    let entry = build_lr_profile_xml(preset);
    let updated_xml = if let Some(close_pos) = existing_xml.rfind("</Profiles>") {
        let mut out = String::with_capacity(existing_xml.len() + entry.len() + 2);
        out.push_str(&existing_xml[..close_pos]);
        out.push_str(&entry);
        out.push('\n');
        out.push_str(&existing_xml[close_pos..]);
        out
    } else {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<LRConfig>\n  <Profiles Type=\"exe\">\n{}\n  </Profiles>\n</LRConfig>\n",
            entry
        )
    };

    fs::write(config_path, updated_xml)
        .map_err(|e| format!("Failed updating {}: {}", config_path.display(), e))?;
    Ok(preset.guid.to_string())
}

/// Resolves the command and arguments to launch `exe` with `launch_locale` via `tool_exe`.
pub fn build_windows_launch_args(
    tool_exe: &Path,
    tool_kind: LocaleToolKind,
    launch_locale: &str,
    game_exe: &Path,
) -> Result<Vec<String>, String> {
    let locale = launch_locale.trim();
    let game_str = game_exe.to_string_lossy().to_string();

    if let Some(guid) = locale.strip_prefix("profile:") {
        let guid = guid.trim();
        if guid.is_empty() {
            return Err("Custom locale profile GUID is empty".to_string());
        }
        return Ok(match tool_kind {
            LocaleToolKind::LocaleRemulator => vec![guid.to_string(), game_str],
            LocaleToolKind::LocaleEmulator => {
                vec!["-runas".to_string(), guid.to_string(), game_str]
            }
        });
    }

    let preset = find_preset(locale).ok_or_else(|| {
        format!(
            "Unsupported launch locale '{}'. Choose a built-in locale or a profile:<guid>.",
            locale
        )
    })?;

    let config_path = tool_exe
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(tool_kind.config_filename());

    match tool_kind {
        LocaleToolKind::LocaleRemulator => {
            let guid = ensure_lr_profile(&config_path, preset)?;
            Ok(vec![guid, game_str])
        }
        LocaleToolKind::LocaleEmulator => {
            let existing = fs::read_to_string(&config_path)
                .ok()
                .map(|xml| parse_profiles_xml(&xml))
                .unwrap_or_default();
            if let Some(found) = existing
                .into_iter()
                .find(|p| p.location.eq_ignore_ascii_case(preset.code))
            {
                return Ok(vec!["-runas".to_string(), found.guid, game_str]);
            }
            if preset.code.eq_ignore_ascii_case("ja-JP") {
                // LEProc.exe -run defaults to Japanese (ja-JP) when no profile is matched.
                return Ok(vec!["-run".to_string(), game_str]);
            }
            Err(format!(
                "No {} profile found in LEConfig.xml. Create one in LEGUI.exe, or switch to Locale Remulator in Settings.",
                preset.code
            ))
        }
    }
}

/// Downloads the latest Locale Remulator release from GitHub into `app_data_dir/locale-remulator`.
pub async fn download_locale_remulator(
    app_data_dir: &Path,
) -> Result<LocaleEmulatorStatus, String> {
    if !cfg!(windows) {
        return Err("Locale Remulator download is only needed on Windows. Linux and macOS use LANG/LC_ALL natively.".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent("VNSync/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let release: serde_json::Value = client
        .get("https://api.github.com/repos/InWILL/Locale_Remulator/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Failed checking Locale Remulator release: {}", e))?
        .error_for_status()
        .map_err(|e| format!("GitHub API error: {}", e))?
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub release response: {}", e))?;

    let asset_url = release["assets"]
        .as_array()
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a["name"].as_str()?;
                if name.to_ascii_lowercase().ends_with(".zip") {
                    a["browser_download_url"].as_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| "No .zip asset found in the latest Locale Remulator release".to_string())?;

    let bytes = client
        .get(&asset_url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading Locale Remulator: {}", e))?
        .error_for_status()
        .map_err(|e| format!("Download failed: {}", e))?
        .bytes()
        .await
        .map_err(|e| format!("Failed reading download stream: {}", e))?;

    let dest_dir = managed_lr_dir(app_data_dir);
    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;

    let zip_path = dest_dir.join("locale_remulator.zip");
    fs::write(&zip_path, &bytes).map_err(|e| format!("Failed saving archive: {}", e))?;

    // Windows 10 1803+ and Windows 11 ship bsdtar (tar.exe) which extracts .zip natively.
    let extract = Command::new("tar.exe")
        .args([
            "-xf",
            &zip_path.to_string_lossy(),
            "-C",
            &dest_dir.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("Failed running tar.exe to extract archive: {}", e))?;

    let _ = fs::remove_file(&zip_path);
    if !extract.success() {
        return Err("Failed to extract Locale Remulator archive".to_string());
    }

    let (lr_exe, _) = resolve_candidate_path(&dest_dir).ok_or_else(|| {
        "Extracted archive did not contain LRProc.exe. Windows Defender may have quarantined it."
            .to_string()
    })?;

    // Pre-seed all built-in presets in LRConfig.xml so they appear in the UI immediately.
    let config_path = lr_exe
        .parent()
        .unwrap_or(&dest_dir)
        .join("LRConfig.xml");
    for preset in PRESETS {
        let _ = ensure_lr_profile(&config_path, preset);
    }

    Ok(get_locale_emulator_status("", app_data_dir))
}

/// Validates that locale launch can proceed before spawning the background thread,
/// returning a prepared launch plan.
pub enum LaunchPlan {
    Direct,
    #[cfg(not(windows))]
    UnixEnv {
        unix_locale: String,
    },
    #[cfg(windows)]
    WindowsEmulator {
        tool_exe: PathBuf,
        args: Vec<String>,
    },
}

pub fn prepare_launch(
    launch_locale: &str,
    configured_tool_path: &str,
    app_data_dir: &Path,
    game_exe: &Path,
) -> Result<LaunchPlan, String> {
    let locale = launch_locale.trim();
    if locale.is_empty() {
        return Ok(LaunchPlan::Direct);
    }

    #[cfg(not(windows))]
    {
        let _ = (configured_tool_path, app_data_dir, game_exe);
        let unix_locale = find_preset(locale)
            .map(|p| p.unix_locale.to_string())
            .unwrap_or_else(|| locale.to_string());
        Ok(LaunchPlan::UnixEnv { unix_locale })
    }

    #[cfg(windows)]
    {
        let (tool_exe, tool_kind, _) = find_locale_tool(configured_tool_path, app_data_dir)
            .ok_or_else(|| {
                "Locale Emulator / Locale Remulator is not configured. Open Settings → Device & Auto-Sync → Locale Emulation to download Locale Remulator or select LRProc.exe / LEProc.exe."
                    .to_string()
            })?;
        let args = build_windows_launch_args(&tool_exe, tool_kind, locale, game_exe)?;
        Ok(LaunchPlan::WindowsEmulator { tool_exe, args })
    }
}

/// Executes the prepared launch plan and waits until the game process finishes.
pub fn run_launch_plan(plan: &LaunchPlan, game_exe: &Path, work_dir: &Path) -> Result<(), String> {
    match plan {
        LaunchPlan::Direct => {
            Command::new(game_exe)
                .current_dir(work_dir)
                .status()
                .map_err(|e| e.to_string())?;
            Ok(())
        }
        #[cfg(not(windows))]
        LaunchPlan::UnixEnv { unix_locale } => {
            Command::new(game_exe)
                .current_dir(work_dir)
                .env("LANG", unix_locale)
                .env("LC_ALL", unix_locale)
                .status()
                .map_err(|e| e.to_string())?;
            Ok(())
        }
        #[cfg(windows)]
        LaunchPlan::WindowsEmulator { tool_exe, args } => {
            run_windows_process_tree(tool_exe, args, work_dir)
        }
    }
}

/// Quotes one argument according to Windows CreateProcessW / CommandLineToArgvW rules.
pub fn quote_win32_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c == ' ' || c == '\t' || c == '"') {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            _ => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(ch);
            }
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Runs `tool_exe` inside a Win32 Job Object and waits until both the injector and the
/// spawned game process tree exit, so playtime tracking and auto-save on exit still work.
#[cfg(windows)]
fn run_windows_process_tree(
    tool_exe: &Path,
    args: &[String],
    work_dir: &Path,
) -> Result<(), String> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::IO::{CreateIoCompletionPort, GetQueuedCompletionStatus};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectAssociateCompletionPortInformation,
        SetInformationJobObject, JOBOBJECT_ASSOCIATE_COMPLETION_PORT,
    };
    use windows::Win32::System::Threading::{
        CreateProcessW, ResumeThread, CREATE_SUSPENDED, INFINITE, PROCESS_INFORMATION,
        STARTUPINFOW,
    };

    const JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO: u32 = 4;

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() && !self.0 .0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    let mut cmd_parts = Vec::with_capacity(args.len() + 1);
    cmd_parts.push(quote_win32_arg(&tool_exe.to_string_lossy()));
    for a in args {
        cmd_parts.push(quote_win32_arg(a));
    }
    let mut cmd_line = to_wide_null(&cmd_parts.join(" "));
    let app_name = to_wide_null(&tool_exe.to_string_lossy());
    let cwd = to_wide_null(&work_dir.to_string_lossy());

    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null())
            .map_err(|e| format!("CreateJobObjectW failed: {}", e))?;
        let job_guard = HandleGuard(job);

        let iocp = CreateIoCompletionPort(INVALID_HANDLE_VALUE, None, 0, 1)
            .map_err(|e| format!("CreateIoCompletionPort failed: {}", e))?;
        let iocp_guard = HandleGuard(iocp);

        let port_info = JOBOBJECT_ASSOCIATE_COMPLETION_PORT {
            CompletionKey: job.0,
            CompletionPort: iocp,
        };
        SetInformationJobObject(
            job,
            JobObjectAssociateCompletionPortInformation,
            &port_info as *const _ as *const c_void,
            size_of::<JOBOBJECT_ASSOCIATE_COMPLETION_PORT>() as u32,
        )
        .map_err(|e| format!("SetInformationJobObject failed: {}", e))?;

        let mut si = STARTUPINFOW::default();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi = PROCESS_INFORMATION::default();

        CreateProcessW(
            PCWSTR(app_name.as_ptr()),
            Some(PWSTR(cmd_line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_SUSPENDED,
            None,
            PCWSTR(cwd.as_ptr()),
            &si,
            &mut pi,
        )
        .map_err(|e| format!("Failed launching {}: {}", tool_exe.display(), e))?;

        let _proc_guard = HandleGuard(pi.hProcess);
        let _thread_guard = HandleGuard(pi.hThread);

        // Assign before resuming so child processes spawned by LRProc/LEProc inherit the job.
        let assigned = AssignProcessToJobObject(job, pi.hProcess).is_ok();
        ResumeThread(pi.hThread);

        if assigned {
            let mut msg_id: u32 = 0;
            let mut key: usize = 0;
            let mut overlapped = std::ptr::null_mut();
            while GetQueuedCompletionStatus(
                iocp,
                &mut msg_id,
                &mut key,
                &mut overlapped,
                INFINITE,
            )
            .is_ok()
            {
                if key == job.0 as usize && msg_id == JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO {
                    break;
                }
            }
        } else {
            let _ = windows::Win32::System::Threading::WaitForSingleObject(pi.hProcess, INFINITE);
        }

        drop(iocp_guard);
        drop(job_guard);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lr_and_le_profiles_xml() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<LRConfig>
  <Profiles Type="exe">
    <Profile Name="Run in Japanese" Guid="ca46b757-f59d-42eb-85b0-e8a3316bc347">
      <Location>ja-JP</Location>
      <CodePage>932</CodePage>
    </Profile>
    <Profile Name="Korean" guid="aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee">
      <Location>ko-KR</Location>
    </Profile>
  </Profiles>
</LRConfig>"#;

        let profiles = parse_profiles_xml(xml);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].name, "Run in Japanese");
        assert_eq!(profiles[0].guid, "ca46b757-f59d-42eb-85b0-e8a3316bc347");
        assert_eq!(profiles[0].location, "ja-JP");
        assert_eq!(profiles[1].name, "Korean");
        assert_eq!(profiles[1].location, "ko-KR");
    }

    #[test]
    fn ensure_lr_profile_creates_appends_and_reuses() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("LRConfig.xml");

        let ja_guid = ensure_lr_profile(&cfg, find_preset("ja-JP").unwrap()).unwrap();
        let zh_guid = ensure_lr_profile(&cfg, find_preset("zh-CN").unwrap()).unwrap();
        let ja_again = ensure_lr_profile(&cfg, find_preset("ja-JP").unwrap()).unwrap();

        assert_eq!(ja_guid, ja_again);
        assert_ne!(ja_guid, zh_guid);

        let profiles = parse_profiles_xml(&fs::read_to_string(&cfg).unwrap());
        assert_eq!(profiles.len(), 2);
    }

    #[test]
    fn builds_windows_args_for_lr_and_le() {
        let tmp = tempfile::tempdir().unwrap();
        let lr = tmp.path().join("LRProc.exe");
        let le = tmp.path().join("LEProc.exe");
        let game = Path::new(r"C:\Games\My VN\game.exe");

        let lr_args =
            build_windows_launch_args(&lr, LocaleToolKind::LocaleRemulator, "ja-JP", game).unwrap();
        assert_eq!(lr_args.len(), 2);
        assert_eq!(lr_args[1], r"C:\Games\My VN\game.exe");

        let lr_custom = build_windows_launch_args(
            &lr,
            LocaleToolKind::LocaleRemulator,
            "profile:abc-123",
            game,
        )
        .unwrap();
        assert_eq!(lr_custom, vec!["abc-123", r"C:\Games\My VN\game.exe"]);

        // LEProc falls back to `-run` for ja-JP when no LEConfig.xml exists.
        let le_ja =
            build_windows_launch_args(&le, LocaleToolKind::LocaleEmulator, "ja-JP", game).unwrap();
        assert_eq!(le_ja, vec!["-run", r"C:\Games\My VN\game.exe"]);

        let le_custom = build_windows_launch_args(
            &le,
            LocaleToolKind::LocaleEmulator,
            "profile:def-456",
            game,
        )
        .unwrap();
        assert_eq!(
            le_custom,
            vec!["-runas", "def-456", r"C:\Games\My VN\game.exe"]
        );
    }

    #[test]
    fn quotes_win32_args_correctly() {
        assert_eq!(quote_win32_arg("simple"), "simple");
        assert_eq!(
            quote_win32_arg(r"C:\Games\My VN\game.exe"),
            r#""C:\Games\My VN\game.exe""#
        );
        assert_eq!(quote_win32_arg(r#"a "b" c\"#), r#""a \"b\" c\\""#);
    }
}
