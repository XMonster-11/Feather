use std::{
    collections::{BTreeMap, HashMap},
    mem::{size_of, zeroed},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{SystemInformation::*, Threading::*, WindowsProgramming::SYSTEM_PROCESS_INFORMATION},
};

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(
        class: u32,
        data: *mut std::ffi::c_void,
        len: u32,
        used: *mut u32,
    ) -> i32;
    fn NtQueryInformationProcess(
        h: HANDLE,
        class: u32,
        data: *mut std::ffi::c_void,
        len: u32,
        used: *mut u32,
    ) -> i32;
}

// Read only the command line of Java hosts. Never store it in the snapshot.
pub(crate) unsafe fn gradle(h: HANDLE) -> bool {
    let mut buf = vec![0usize; 8256];
    let mut used = 0;
    let start = buf.as_mut_ptr() as usize;
    let cap = buf.len() * size_of::<usize>();
    if NtQueryInformationProcess(h, 60, start as _, cap as _, &mut used) != 0 || used < 16 {
        return false;
    }
    let len = buf[0] & 65535;
    let p = buf[1];
    if p < start + 16 || p % 2 != 0 || p.saturating_add(len) > start + cap {
        return false;
    }
    let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, len / 2));
    is_gradle(&s)
}
fn is_gradle(cmd: &str) -> bool {
    cmd.split_ascii_whitespace()
        .any(|x| x == "org.gradle.launcher.daemon.bootstrap.GradleDaemon")
}
fn label(file: &str, g: bool) -> (&str, &'static str, &'static str) {
    match file {
        "java.exe" | "javaw.exe" if g => (
            "Gradle daemon",
            "Development",
            "Build worker. Check for active builds before closing.",
        ),
        "java.exe" | "javaw.exe" => (
            "Java host",
            "Runtime",
            "Multiple apps use Java. The workload is unconfirmed.",
        ),
        "code.exe" => (
            "Visual Studio Code",
            "Development",
            "Editor and helpers. Save work before closing the editor.",
        ),
        "brave.exe" => (
            "Brave",
            "Browser",
            "Separate workers handle tabs and extensions. Check the browser task manager.",
        ),
        "chatgpt.exe" => (
            "ChatGPT",
            "Assistant",
            "Desktop app and helpers. Check for ongoing work.",
        ),
        "codex.exe" => (
            "Codex",
            "Development",
            "Coding agent or desktop helper. Check active tasks before closing.",
        ),
        "pwsh.exe" | "powershell.exe" | "cmd.exe" | "windowsterminal.exe" => (
            file,
            "Terminal",
            "Shell or terminal. Closing it may interrupt running commands.",
        ),
        "searchapp.exe"
        | "searchhost.exe"
        | "searchindexer.exe"
        | "searchprotocolhost.exe"
        | "searchfilterhost.exe" => (
            file,
            "Windows search",
            "Windows search or indexing component. Check indexing settings for sustained activity.",
        ),
        "nvcontainer.exe" | "nvdisplay.container.exe" => (
            file,
            "Graphics",
            "NVIDIA helper name. Check the path and leave driver components running.",
        ),
        "runtimebroker.exe"
        | "sihost.exe"
        | "taskhostw.exe"
        | "conhost.exe"
        | "startmenuexperiencehost.exe"
        | "shellexperiencehost.exe"
        | "fontdrvhost.exe"
        | "dllhost.exe"
        | "ctfmon.exe"
        | "audiodg.exe" => (
            file,
            "Windows",
            "Shared Windows component name. Leave running.",
        ),
        "docker desktop.exe" | "com.docker.backend.exe" => (
            file,
            "Development",
            "Check running containers before quitting Docker Desktop.",
        ),
        "vmmem" | "vmmemwsl" => (
            file,
            "Virtualization",
            "Virtual machine memory. Check WSL and container workloads.",
        ),
        "adb.exe" => (
            "Android Debug Bridge",
            "Development",
            "Android device connections may rely on this service.",
        ),
        "spotify.exe" | "vlc.exe" => (
            file,
            "Media",
            "Check playback or active media tasks before closing.",
        ),
        "notepad++.exe" => ("Notepad++", "Editor", "Save open documents before closing."),
        "chrome.exe" => (
            "Google Chrome",
            "Browser",
            "Tabs, extensions and helpers commonly use separate processes.",
        ),
        "msedge.exe" => (
            "Microsoft Edge",
            "Browser",
            "Check tabs, downloads and background apps.",
        ),
        "firefox.exe" => (
            "Firefox",
            "Browser",
            "Multiple browser workers are expected.",
        ),
        "msedgewebview2.exe" => (
            "Edge WebView2",
            "Runtime",
            "Other apps use this embedded browser. Keep with its host.",
        ),
        "svchost.exe" => (
            "Windows service host",
            "Services",
            "Many Windows services share this name. Leave running.",
        ),
        "explorer.exe" => (
            "Windows Explorer",
            "Desktop",
            "Provides the desktop, taskbar and file windows.",
        ),
        "dwm.exe" => (
            "Desktop Window Manager",
            "Display",
            "Composes windows for the desktop. Leave running.",
        ),
        "msmpeng.exe" => (
            "Microsoft Defender",
            "Security",
            "Security scanning. Leave running.",
        ),
        "system" | "registry" | "smss.exe" | "wininit.exe" | "winlogon.exe" | "csrss.exe"
        | "services.exe" | "lsass.exe" | "memory compression" => {
            (file, "Windows", "System component name. Leave running.")
        }
        "steam.exe" | "steamwebhelper.exe" => (
            file,
            "Gaming",
            "Steam client or helper. Games may depend on it.",
        ),
        "discord.exe" => ("Discord", "Chat", "May be handling voice or an overlay."),
        "onedrive.exe" => (
            "OneDrive",
            "Sync",
            "Pause in OneDrive if transfers can wait.",
        ),
        "node.exe" | "python.exe" | "pythonw.exe" | "dotnet.exe" => (
            file,
            "Runtime",
            "Shared runtime. Check the parent before acting.",
        ),
        "feather.exe" => (
            "Feather",
            "Monitor",
            "This process monitor. Close the window to exit.",
        ),
        _ => (
            file,
            "Unclassified",
            "Check the path and parent. An unfamiliar name alone is not a problem.",
        ),
    }
}
pub(crate) fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64
}
#[derive(Default)]
pub struct Group {
    pub visible: bool,
    pub hidden: bool,
    pub waiting: bool,
    pub focused: bool,
    pub session_zero: bool,
    pub quiet: f64,
    pub service: Option<String>,
    pub keep: bool,
    pub skip_game: bool,
    pub muted: bool,
    pub private: u64,
    pub parents: Vec<String>,
    pub children: Vec<String>,
    pub findings: Vec<crate::watch::Finding>,
    pub detached: usize,
    pub starts: usize,
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub note: &'static str,
    pub ids: Vec<(u32, u32)>,
    pub born: Vec<u64>,
    pub ram: Option<u64>,
    pub cpu: Option<f64>,
    pub io: Option<f64>,
}
impl Group {
    pub fn review(&self) -> bool {
        !self.findings.is_empty()
    }
}
#[derive(Default)]
pub struct Scan {
    watch: crate::watch::Watch,
    pub groups: Vec<Group>,
    pub count: usize,
    pub used: u64,
    pub total: u64,
    pub own: u64,
    pub busy: Option<f64>,
    cache: HashMap<(u32, u64), (String, bool)>,
    prev: HashMap<(u32, u64), (u64, u64)>,
    last: Option<Instant>,
    system: Option<(u64, u64)>,
}
impl Scan {
    pub fn update(&mut self) -> bool {
        unsafe {
            // Aligned storage for the variable-length SystemProcessInformation list.
            let mut buf = vec![0u64; 131072];
            let mut bytes = 0;
            loop {
                let status = NtQuerySystemInformation(
                    5,
                    buf.as_mut_ptr().cast(),
                    (buf.len() * 8) as _,
                    &mut bytes,
                );
                if status == 0 {
                    break;
                }
                if status as u32 != 0xc0000004 || buf.len() >= 8388608 {
                    return false;
                }
                buf.resize(buf.len() * 2, 0);
            }
            let base = buf.as_ptr() as usize;
            let limit = base + buf.len() * 8;
            let mut offset = 0;
            let now = Instant::now();
            let previous = self.last.replace(now);
            let denom = previous.map(|old| {
                (now - old).as_secs_f64() * 100000.0 * GetActiveProcessorCount(0xffff) as f64
            });
            let mut cached = std::mem::take(&mut self.cache);
            let mut old = std::mem::take(&mut self.prev);
            let mut births = HashMap::new();
            let mut groups = BTreeMap::new();
            self.count = 0;
            let mut path = [0u16; 32768];
            loop {
                if offset + size_of::<SYSTEM_PROCESS_INFORMATION>() > buf.len() * 8 {
                    return false;
                }
                let e = &*((base + offset) as *const SYSTEM_PROCESS_INFORMATION);
                let id = e.UniqueProcessId as u32;
                if id != 0 {
                    self.count += 1;
                    let p = e.ImageName.Buffer as usize;
                    let len = e.ImageName.Length as usize;
                    let file = if p >= base && p % 2 == 0 && p.saturating_add(len) <= limit {
                        String::from_utf16_lossy(std::slice::from_raw_parts(
                            p as *const u16,
                            len / 2,
                        ))
                        .to_lowercase()
                    } else {
                        format!("PID {id}")
                    };
                    let field = |n| u64::from_le_bytes(e.Reserved1[n..n + 8].try_into().unwrap());
                    let key = (id, field(24));
                    births.insert(id, key.1);
                    let (mut exe, mut cpu, mut io, mut daemon) = (String::new(), None, None, false);
                    if let Some((path, known)) = cached.remove(&key) {
                        exe = path;
                        daemon = known
                    } else {
                        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
                        if !h.is_null() {
                            let mut n = path.len() as u32;
                            if QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut n) != 0 {
                                exe = String::from_utf16_lossy(&path[..n as usize])
                            }
                            if matches!(file.as_str(), "java.exe" | "javaw.exe") {
                                daemon = gradle(h)
                            }
                            CloseHandle(h);
                        }
                    }
                    if !exe.is_empty()
                        && (!matches!(file.as_str(), "java.exe" | "javaw.exe") || daemon)
                    {
                        self.cache.insert(key, (exe.clone(), daemon));
                    }
                    let ram = e.WorkingSetSize as u64;
                    if id == std::process::id() {
                        self.own = ram
                    }
                    // Windows x64 layout: creation, user and kernel times at offsets 32,40,48.
                    // Transfer counts include file, device and network I/O, not just disk.

                    let time = field(32).saturating_add(field(40));
                    let transfer = (e.Reserved7[3] as u64).saturating_add(e.Reserved7[4] as u64);
                    if let (Some((before, prior)), Some(d)) = (old.remove(&key), denom) {
                        cpu = Some(time.saturating_sub(before) as f64 / d.max(1.));
                        io = Some(
                            transfer.saturating_sub(prior) as f64
                                / (now - previous.unwrap()).as_secs_f64().max(0.001),
                        );
                    }
                    self.prev.insert(key, (time, transfer));
                    let (name, kind, note) = crate::insights::catalogue()
                        .get(file.as_str())
                        .copied()
                        .unwrap_or_else(|| label(&file, daemon));
                    let row = groups
                        .entry((file.clone(), exe.to_lowercase(), daemon))
                        .or_insert_with(|| Group {
                            name: name.into(),
                            path: if exe.is_empty() {
                                format!("{file}   (path unavailable)")
                            } else {
                                exe
                            },
                            kind,
                            note,
                            ..Default::default()
                        });
                    if cpu.is_none() {
                        row.starts += 1;
                    }
                    // WorkingSetPrivateSize in the x64 process information header.
                    row.session_zero |= e.SessionId == 0;
                    row.private += field(0).min(ram);
                    row.born.push(key.1);
                    row.ids.push((id, e.Reserved2 as u32));
                    *row.ram.get_or_insert(0) += ram;
                    if let Some(v) = io {
                        *row.io.get_or_insert(0.) += v
                    }
                    if let Some(c) = cpu {
                        *row.cpu.get_or_insert(0.) += c
                    }
                }
                if e.NextEntryOffset == 0 {
                    break;
                }
                if e.NextEntryOffset % 8 != 0 {
                    return false;
                }
                offset += e.NextEntryOffset as usize;
            }
            self.groups = groups.into_values().collect();
            crate::needs::observe(&mut self.groups);
            crate::insights::link(&mut self.groups);
            for g in &mut self.groups {
                if g.name == "uihost.exe"
                    && g.parents.iter().any(|n| n.contains("McAfee WebAdvisor"))
                {
                    g.kind = "Security";
                    g.note = "Started by McAfee WebAdvisor. Leave the security helper running."
                }
                if g.name == "cc_engine_x64.exe"
                    && g.parents.iter().any(|n| n == "MSI Center helper")
                {
                    g.kind = "Device";
                    g.note = "Started by MSI Center. Check hardware settings in MSI Center."
                }
                if g.name == "dcv2.exe" && crate::needs::msi_center(&g.path) {
                    g.kind = "Device";
                    g.note = "Located in the MSI software folder. Check device profiles first."
                }
            }
            self.watch.observe(&mut self.groups, &births, now);
            let mut mem: MEMORYSTATUSEX = zeroed();
            mem.dwLength = size_of::<MEMORYSTATUSEX>() as _;
            if GlobalMemoryStatusEx(&mut mem) != 0 {
                self.total = mem.ullTotalPhys;
                self.used = self.total - mem.ullAvailPhys
            }
            let [mut i, mut k, mut u] = [FILETIME::default(); 3];
            if GetSystemTimes(&mut i, &mut k, &mut u) != 0 {
                let total = ticks(k) + ticks(u);
                if let Some((a, b)) = self.system.replace((ticks(i), total)) {
                    let dt = total.saturating_sub(b);
                    if dt > 0 {
                        self.busy = Some(
                            100. * dt.saturating_sub(ticks(i).saturating_sub(a)) as f64 / dt as f64,
                        )
                    }
                }
            }
            true
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn java_classification() {
        assert!(is_gradle(
            "java -cp x org.gradle.launcher.daemon.bootstrap.GradleDaemon 6.7"
        ));
        assert!(!is_gradle("java -jar GradleDaemon.jar"));
        assert_eq!(label("java.exe", false).0, "Java host");
        assert_eq!(label("random.exe", false).1, "Unclassified");
    }
    #[test]
    fn alert_threshold() {
        let mut g = Group {
            name: "Gradle daemon".into(),
            ..Default::default()
        };
        g.ids = vec![(1, 2); 7];
        crate::watch::Watch::default().observe(
            std::slice::from_mut(&mut g),
            &HashMap::new(),
            Instant::now(),
        );
        assert!(!g.review());
        g.ids.push((3, 4));
        crate::watch::Watch::default().observe(
            std::slice::from_mut(&mut g),
            &HashMap::new(),
            Instant::now(),
        );
        assert!(g.review());
        g.name = "Java host".into();
        crate::watch::Watch::default().observe(
            std::slice::from_mut(&mut g),
            &HashMap::new(),
            Instant::now(),
        );
        assert!(!g.review());
    }
    #[test]
    fn real_snapshot() {
        let mut s = Scan::default();
        assert!(s.update());
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(s.update());
        assert_eq!(s.count, s.groups.iter().map(|g| g.ids.len()).sum::<usize>());
        assert!(s.own > 0);
        let mut missing = Vec::new();
        for g in &s.groups {
            if g.kind == "Unclassified" {
                missing.push(g.name.as_str());
            }
        }
        println!("{} unknown groups", missing.len());
        if std::env::var_os("FEATHER_AUDIT").is_some() {
            println!("{missing:?}");
            for g in &s.groups {
                if g.need(0) == crate::needs::Need::Optional {
                    println!("Optional {} {} KiB private", g.name, g.private / 1024)
                }
            }
        }
        println!(
            "{} processes, {} groups, {} KiB self, {} readable memory",
            s.count,
            s.groups.len(),
            s.own / 1024,
            s.groups.iter().filter(|g| g.ram.is_some()).count()
        );
    }
}
