//! User-initiated actions on a frozen snapshot. Never enumerate new targets after confirmation.
use crate::scan::{gradle, ticks, Group};
use std::{mem::size_of, ptr::null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Security::*,
        System::{SystemInformation::GetWindowsDirectoryW, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Close,
    Lower,
    Normal,
    End,
}
impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Close => "Request close",
            Self::Lower => "Lower priority to Below normal",
            Self::Normal => "Set Below normal back to Normal",
            Self::End => "Force end group",
        }
    }
    fn warning(self) -> &'static str {
        match self{
Self::Close=>"Ask visible windows to close. Save prompts may appear. Background workers may remain.",
Self::Lower=>"Only Normal priority processes will change. Apps may respond more slowly.",
Self::Normal=>"Only Below normal processes will change. This can increase competition for CPU.",
Self::End=>"Unsaved work can be lost and active tasks interrupted. This cannot be undone. Save work first.",
}
    }
}

#[derive(Clone)]
pub struct Plan {
    name: String,
    path: String,
    ids: Vec<(u32, u64)>,
    daemon: bool,
}
fn supported(path: &str, daemon: bool) -> bool {
    let p = std::path::Path::new(path);
    if !p.is_absolute() {
        return false;
    }
    let file = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    #[cfg(test)]
    if !daemon && file == "feather-fixture.exe" {
        return true;
    }
    if daemon {
        return matches!(file.as_str(), "java.exe" | "javaw.exe");
    }
    matches!(
        file.as_str(),
        "chrome.exe"
            | "firefox.exe"
            | "brave.exe"
            | "msedge.exe"
            | "code.exe"
            | "discord.exe"
            | "chatgpt.exe"
            | "spotify.exe"
            | "vlc.exe"
            | "notepad++.exe"
            | "steam.exe"
    )
}
// A small extra set can receive WM_CLOSE only. This does not authorize priority
// changes, forced termination or automatic inclusion in Gaming Mode.
fn window_only(path: &str) -> bool {
    let path = std::path::Path::new(path);
    path.is_absolute()
        && matches!(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
                .as_str(),
            "nox.exe"
                | "multiplayermanager.exe"
                | "deepseek harness.exe"
                | "snippingtool.exe"
                | "systemsettings.exe"
                | "video.ui.exe"
                | "winword.exe"
                | "excel.exe"
                | "powerpnt.exe"
                | "opera.exe"
                | "vivaldi.exe"
                | "cursor.exe"
                | "slack.exe"
                | "telegram.exe"
                | "zoom.exe"
                | "whatsapp.exe"
                | "ms-teams.exe"
        )
}
impl Plan {
    pub fn for_window(g: &Group) -> Option<Self> {
        if !g.visible || g.hidden || g.waiting || g.name == "Gradle daemon" {
            return None;
        }
        Self::make(g, true)
    }
    pub fn from_group(g: &Group) -> Option<Self> {
        Self::make(g, false)
    }
    fn make(g: &Group, window: bool) -> Option<Self> {
        let daemon = g.name == "Gradle daemon";
        if g.service.is_some()
            || g.session_zero
            || g.keep
            || !(supported(&g.path, daemon) || window && window_only(&g.path))
            || g.ids.len() != g.born.len()
            || g.ids.is_empty()
        {
            return None;
        }
        let ids = g
            .ids
            .iter()
            .zip(&g.born)
            .map(|(&(id, _), &born)| (id, born))
            .collect();
        Some(Self {
            name: g.name.clone(),
            path: g.path.clone(),
            ids,
            daemon,
        })
    }
    fn preview(&self, a: Action) -> String {
        let list = self
            .ids
            .iter()
            .take(24)
            .map(|x| x.0.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let more = if self.ids.len() > 24 {
            format!(" and {} more", self.ids.len() - 24)
        } else {
            String::new()
        };
        format!("{} — {}\n\n{}\n\nEntire group · {} processes, even when filtering by PID\nPIDs: {list}{more}\n\n{}\n\nIneligible or changed targets will be skipped. Continue?",a.label(),self.name,self.path,self.ids.len(),a.warning())
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

unsafe fn token(h: HANDLE) -> Option<Handle> {
    let mut t = null_mut();
    if OpenProcessToken(h, TOKEN_QUERY, &mut t) == 0 {
        return None;
    }
    Some(Handle(t))
}
unsafe fn identity(t: &Handle, user: &mut [usize; 64]) -> Option<u32> {
    let mut len = 0;
    let mut session = 0u32;
    if GetTokenInformation(
        t.0,
        TokenUser,
        user.as_mut_ptr().cast(),
        std::mem::size_of_val(user) as u32,
        &mut len,
    ) == 0
        || len < size_of::<TOKEN_USER>() as u32
    {
        return None;
    }
    if GetTokenInformation(
        t.0,
        TokenSessionId,
        (&mut session as *mut u32).cast(),
        4,
        &mut len,
    ) == 0
        || session == 0
    {
        return None;
    }
    Some(session)
}
unsafe fn same_user(h: HANDLE) -> Option<()> {
    let mut a = [0usize; 64];
    let mut b = [0usize; 64];
    let own = identity(&token(GetCurrentProcess())?, &mut a)?;
    let other = identity(&token(h)?, &mut b)?;
    if own != other
        || EqualSid(
            (*(a.as_ptr() as *const TOKEN_USER)).User.Sid,
            (*(b.as_ptr() as *const TOKEN_USER)).User.Sid,
        ) == 0
    {
        return None;
    }
    Some(())
}
unsafe fn checked(plan: &Plan, id: u32, born: u64, a: Action) -> Option<Handle> {
    if id <= 4
        || id == std::process::id()
        || born == 0
        || !(supported(&plan.path, plan.daemon) || a == Action::Close && window_only(&plan.path))
    {
        return None;
    }
    let rights = match a {
        Action::Close => 0,
        Action::End => PROCESS_TERMINATE,
        _ => PROCESS_SET_INFORMATION,
    };
    let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | rights, 0, id);
    if raw.is_null() {
        return None;
    }
    let h = Handle(raw);
    let mut critical = 1;
    if IsProcessCritical(raw, &mut critical) == 0 || critical != 0 {
        return None;
    }
    let [mut creation, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
    if GetProcessTimes(raw, &mut creation, &mut exit, &mut kernel, &mut user) == 0
        || ticks(creation) != born
        || ticks(exit) != 0
    {
        return None;
    }
    same_user(raw)?;
    let mut win = [0u16; 1024];
    let n = GetWindowsDirectoryW(win.as_mut_ptr(), win.len() as u32) as usize;
    if n == 0 || n >= win.len() {
        return None;
    }
    let windows = String::from_utf16_lossy(&win[..n]).to_lowercase();
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    if QueryFullProcessImageNameW(raw, 0, path.as_mut_ptr(), &mut len) == 0 {
        return None;
    }
    let actual = String::from_utf16(&path[..len as usize]).ok()?;
    if actual != plan.path
        || (actual.to_lowercase().starts_with(&(windows.clone() + "\\"))
            && !(a == Action::Close
                && [
                    r"\immersivecontrolpanel\systemsettings.exe",
                    r"\system32\snippingtool.exe",
                ]
                .iter()
                .any(|suffix| actual.to_lowercase() == format!("{windows}{suffix}"))))
        || (plan.daemon && !gradle(raw))
    {
        return None;
    }
    Some(h)
}

#[derive(Default)]
struct Windows {
    pid: u32,
    items: Vec<HWND>,
}
unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> i32 {
    let windows = &mut *(data as *mut Windows);
    let mut pid = 0;
    if GetWindowThreadProcessId(hwnd, &mut pid) != 0
        && pid == windows.pid
        && crate::needs::state(hwnd) == crate::needs::WindowState::Ready
    {
        windows.items.push(hwnd)
    }
    1
}
unsafe fn request_close(pid: u32) -> bool {
    let mut windows = Windows {
        pid,
        ..Default::default()
    };
    if EnumWindows(Some(collect), (&mut windows as *mut Windows) as isize) == 0 {
        return false;
    }
    let mut sent = false;
    for hwnd in windows.items {
        let mut owner = 0;
        if GetWindowThreadProcessId(hwnd, &mut owner) != 0
            && owner == pid
            && crate::needs::state(hwnd) == crate::needs::WindowState::Ready
            && PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0
        {
            sent = true
        }
    }
    sent
}
unsafe fn apply(plan: &Plan, action: Action) -> usize {
    run(plan, action).len()
}
unsafe fn run(plan: &Plan, action: Action) -> Vec<(u32, u64)> {
    let mut done = Vec::new();
    for &(id, born) in &plan.ids {
        let Some(h) = checked(plan, id, born, action) else {
            continue;
        };
        let ok = match action {
            Action::Close => request_close(id),
            Action::Lower => {
                GetPriorityClass(h.0) == NORMAL_PRIORITY_CLASS
                    && SetPriorityClass(h.0, BELOW_NORMAL_PRIORITY_CLASS) != 0
            }
            Action::Normal => {
                GetPriorityClass(h.0) == BELOW_NORMAL_PRIORITY_CLASS
                    && SetPriorityClass(h.0, NORMAL_PRIORITY_CLASS) != 0
            }
            Action::End => TerminateProcess(h.0, 1) != 0,
        };
        if ok {
            done.push((id, born))
        }
    }
    done
}

impl Plan {
    // Gaming mode deliberately exposes no force-termination action.
    pub fn lower_for_game(&self) -> Self {
        let ids = unsafe { run(self, Action::Lower) };
        Self {
            ids,
            ..self.clone()
        }
    }
    pub fn restore_game(&self) -> usize {
        unsafe { apply(self, Action::Normal) }
    }
    pub fn close_for_game(&self) -> usize {
        if self.daemon {
            0
        } else {
            unsafe { apply(self, Action::Close) }
        }
    }
    pub fn count(&self) -> usize {
        self.ids.len()
    }
    pub fn subset(&self, live: &Self) -> Option<Self> {
        if self.path != live.path || self.daemon != live.daemon || self.name != live.name {
            return None;
        }
        let mut result = self.clone();
        result.ids.retain(|key| live.ids.contains(key));
        (!result.ids.is_empty()).then_some(result)
    }
}
pub unsafe fn confirm_game(hwnd: HWND, summary: &str) -> bool {
    MessageBoxW(
        hwnd,
        wide(summary).as_ptr(),
        w!("Feather  /  Review Gaming Mode"),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) == IDYES
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn info(hwnd: HWND, s: &str) {
    MessageBoxW(
        hwnd,
        wide(s).as_ptr(),
        w!("Feather  /  Group actions"),
        MB_OK | MB_ICONINFORMATION,
    );
}
pub unsafe fn simple_close(hwnd: HWND, plan: Plan) {
    if plan.daemon {
        return;
    }
    let msg=format!("Ask {} to close its available windows?\n\nSave your work first. This may close multiple instances of the selected app. Background tasks may continue.\n\n{}\n\nFeather will not force the app to quit.",plan.name,plan.path);
    if MessageBoxW(
        hwnd,
        wide(&msg).as_ptr(),
        w!("Feather  /  Review before closing"),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) != IDYES
    {
        return;
    }
    send_and_verify(hwnd, plan);
}

struct Receipt {
    plan: Plan,
    sent: usize,
}
thread_local! {static RECEIPTS:std::cell::RefCell<Vec<Receipt>>=const{std::cell::RefCell::new(Vec::new())};}
unsafe fn send_and_verify(hwnd: HWND, plan: Plan) {
    let mut eligible = 0;
    let mut sent = 0;
    for &(id, born) in &plan.ids {
        let Some(_handle) = checked(&plan, id, born, Action::Close) else {
            continue;
        };
        eligible += 1;
        sent += usize::from(request_close(id));
    }
    if sent == 0 {
        let text = if eligible == 0 {
            "Feather could not verify or access the original processes. Refresh and try the app’s own Exit command."
        } else {
            "No close request was delivered. Check for a hidden window, an open dialog or a background app."
        };
        info(hwnd, &format!("{}\n\n{text}", plan.name));
        return;
    }
    if SetTimer(hwnd, 2, 2000, None) == 0 {
        info(
            hwnd,
            "Request sent. Feather couldn’t schedule a follow-up check.",
        );
        return;
    }
    RECEIPTS.with(|r| r.borrow_mut().push(Receipt { plan, sent }));
}

impl Receipt {
    fn outcome(&self, scan: &crate::scan::Scan) -> String {
        let p = &self.plan;
        let mut remaining = 0;
        let mut open = false;
        let mut waiting = false;
        let mut replacement = false;
        for g in &scan.groups {
            let count = g
                .ids
                .iter()
                .zip(&g.born)
                .filter(|((id, _), born)| p.ids.contains(&(*id, **born)))
                .count();
            if count > 0 {
                remaining += count;
                open |= g.visible;
                waiting |= g.waiting;
            }
            if g.path == p.path && g.ids.len() > count {
                replacement = true
            }
        }
        let nox = matches!(
            p.name.as_str(),
            "Nox Android emulator" | "Nox multi-instance manager"
        );
        let status = if remaining == 0 {
            if replacement {
                "The original processes exited, but another instance is running."
            } else {
                "The original processes exited."
            }
        } else if nox {
            "Nox is still running. Check each emulator for an exit prompt. Save your work, then use the Nox multi-instance manager to shut down each device."
        } else if waiting {
            "The app is waiting for input. Check for a save or exit prompt."
        } else if open {
            "A window is still open. The app may be finishing work or asking for confirmation. Check its own Exit command."
        } else {
            "The app has no available main window, but it still has a background process. Check the system tray for an Exit option."
        };
        format!("{}\n\n{status}\n\nRequests sent to {} of {} original processes. Still running at recheck: {remaining}.",p.name,self.sent,p.ids.len())
    }
}
pub unsafe fn verify(hwnd: HWND) {
    KillTimer(hwnd, 2);
    let receipts = RECEIPTS.with(|r| std::mem::take(&mut *r.borrow_mut()));
    if receipts.is_empty() {
        return;
    }
    let results = crate::APP.with(|cell| {
        let mut a = cell.borrow_mut();
        a.refresh();
        if a.failed {
            return "Request sent. Feather could not verify the result.".to_owned();
        }
        receipts
            .iter()
            .map(|r| r.outcome(&a.scan))
            .collect::<Vec<_>>()
            .join("\n\n")
    });
    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, null_mut(), 0);
    info(hwnd, &results)
}
pub unsafe fn menu(hwnd: HWND, plan: Option<Plan>) {
    let Some(plan) = plan else {
        info(hwnd,"Select a supported desktop app or Gradle daemon group in a successful scan. System components, unknown apps and generic runtimes are read-only.");
        return;
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let choices = [Action::Close, Action::Lower, Action::Normal, Action::End];
    for (i, a) in choices.iter().enumerate() {
        if *a == Action::End {
            AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        }
        let flags = if *a == Action::Close && plan.daemon {
            MF_GRAYED
        } else {
            MF_STRING
        };
        AppendMenuW(
            menu,
            flags,
            i + 1,
            wide(&format!("{}…", a.label())).as_ptr(),
        );
    }
    let mut rect = RECT::default();
    GetWindowRect(hwnd, &mut rect);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_CENTERALIGN,
        (rect.left + rect.right) / 2,
        rect.bottom - 42,
        0,
        hwnd,
        null_mut(),
    );
    DestroyMenu(menu);
    if cmd < 1 {
        return;
    }
    let Some(&action) = choices.get(cmd as usize - 1) else {
        return;
    };
    if MessageBoxW(
        hwnd,
        wide(&plan.preview(action)).as_ptr(),
        w!("Feather  /  Confirm group action"),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) != IDYES
    {
        return;
    }
    if action == Action::Close {
        send_and_verify(hwnd, plan);
        return;
    }
    let done = apply(&plan, action);
    let result = match action {
        Action::Close => "Close requests sent. Check for save prompts.",
        Action::End => "Termination requests accepted. Check the next scan for exits.",
        _ => "Priority changes applied.",
    };
    info(hwnd,&format!("{result}\n\nSuccessful: {done} of {} processes\nSkipped or unavailable: {}\n\nA process can exit, be protected, have no visible window or already use another priority.",plan.ids.len(),plan.ids.len()-done));
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process::{Child, Command, Stdio},
        thread::sleep,
        time::{Duration, Instant},
    };

    #[test]
    fn normal_close_does_not_authorize_force() {
        let mut g = Group {
            name: "Nox".into(),
            path: r"C:\Program Files\Nox\bin\Nox.exe".into(),
            ids: vec![(555, 2)],
            born: vec![12],
            visible: true,
            ..Default::default()
        };
        assert!(Plan::for_window(&g).is_some());
        assert!(Plan::from_group(&g).is_none());
        g.hidden = true;
        assert!(Plan::for_window(&g).is_none());
        g.hidden = false;
        g.waiting = true;
        assert!(Plan::for_window(&g).is_none());
        g.waiting = false;
        g.visible = false;
        assert!(Plan::for_window(&g).is_none());
        g.visible = true;
        g.keep = true;
        assert!(Plan::for_window(&g).is_none());
        g.keep = false;
        g.path = r"C:\apps\LEDKeeper2.exe".into();
        assert!(Plan::for_window(&g).is_none());
    }
    #[test]
    fn live_window_check_read_only() {
        if std::env::var_os("FEATHER_WINDOW_AUDIT").is_none() {
            return;
        }
        let mut scan = crate::scan::Scan::default();
        assert!(scan.update());
        for g in scan.groups.iter().filter(|g| {
            matches!(
                g.name.as_str(),
                "Windows Settings"
                    | "Windows video player"
                    | "Nox Android emulator"
                    | "Nox multi-instance manager"
            )
        }) {
            let eligible = Plan::for_window(g).map_or(0, |p| {
                p.ids
                    .iter()
                    .filter(|&&(id, born)| unsafe {
                        checked(&p, id, born, Action::Close).is_some()
                    })
                    .count()
            });
            println!(
                "{} ready={} hidden={} waiting={} verified={eligible}",
                g.name, g.visible, g.hidden, g.waiting
            );
            if g.hidden || g.waiting {
                assert_eq!(eligible, 0)
            }
        }
    }
    #[test]
    fn distinguishes_retained_and_replaced() {
        let mut scan = crate::scan::Scan::default();
        let g = Group {
            path: r"C:\demo\brave.exe".into(),
            ids: vec![(51, 23)],
            born: vec![13],
            visible: true,
            ..Default::default()
        };
        let receipt = Receipt {
            plan: Plan::for_window(&g).unwrap(),
            sent: 1,
        };
        scan.groups.push(g);
        assert!(receipt.outcome(&scan).contains("window is still open"));
        scan.groups[0].visible = false;
        assert!(receipt.outcome(&scan).contains("background process"));
        scan.groups[0].born[0] = 14;
        assert!(receipt.outcome(&scan).contains("another instance"));
        scan.groups.clear();
        assert!(receipt.outcome(&scan).contains("processes exited"));
    }
    #[test]
    fn policy_and_preview() {
        for file in [
            "lsass.exe",
            "svchost.exe",
            "Feather.exe",
            "java.exe",
            "powershell.exe",
            "unrecognized.exe",
            "MsMpEng.exe",
        ] {
            assert!(!supported(&format!(r"C:\apps\{file}"), false));
        }
        assert!(!supported("chrome.exe", false));
        assert!(supported(r"C:\apps\java.exe", true));
        assert!(supported(r"C:\apps\Brave.exe", false));
        let p = Plan {
            name: "Demo".into(),
            path: "Demo path".into(),
            ids: (1..=30).map(|x| (x, 1)).collect(),
            daemon: false,
        };
        let msg = p.preview(Action::End);
        for part in [
            "Entire group",
            "30 processes",
            "6 more",
            "cannot be undone",
            "Demo path",
        ] {
            assert!(msg.contains(part))
        }
    }

    // Executed only by the integration test below. No visible content or user data.
    #[test]
    fn fixture() {
        if std::env::var_os("FEATHER_FIXTURE").is_none() {
            return;
        }
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("Feather test"),
                WS_POPUP,
                -10000,
                -10000,
                1,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let stop = Instant::now() + Duration::from_secs(15);
            while IsWindow(hwnd) != 0 && Instant::now() < stop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                sleep(Duration::from_millis(10));
            }
            assert_eq!(IsWindow(hwnd), 0);
        }
    }

    struct Children(Vec<Child>, std::path::PathBuf);
    impl Drop for Children {
        fn drop(&mut self) {
            for c in &mut self.0 {
                let _ = c.kill();
                let _ = c.wait();
            }
            let _ = std::fs::remove_file(self.1.join("feather-fixture.exe"));
            let _ = std::fs::remove_dir(&self.1);
        }
    }
    #[test]
    fn disposable_group() {
        unsafe {
            // Service-session CI has no interactive desktop. The production guard rejects session zero.
            let t = token(GetCurrentProcess()).unwrap();
            if identity(&t, &mut [0usize; 64]).is_none() {
                eprintln!("Skipping interactive test outside a user session");
                return;
            }
            let own = std::env::current_exe().unwrap();
            let dir = own
                .parent()
                .unwrap()
                .join(format!("fixture-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let mut children = Children(vec![], dir);
            let exe = children.1.join("feather-fixture.exe");
            std::fs::copy(own, &exe).unwrap();
            for _ in 0..3 {
                children.0.push(
                    Command::new(&exe)
                        .args(["--exact", "actions::tests::fixture"])
                        .env("FEATHER_FIXTURE", "1")
                        .stdout(Stdio::null())
                        .spawn()
                        .unwrap(),
                );
            }
            let mut scan = crate::scan::Scan::default();
            let deadline = Instant::now() + Duration::from_secs(6);
            let p = loop {
                assert!(scan.update());
                if let Some(p) = scan.groups.iter().filter_map(Plan::from_group).find(|p| {
                    p.ids.len() == 3
                        && p.ids
                            .iter()
                            .all(|&(id, _)| children.0.iter().any(|c| c.id() == id))
                }) {
                    if p.ids.iter().all(|&(pid, _)| {
                        let mut ws = Windows {
                            pid,
                            ..Default::default()
                        };
                        EnumWindows(Some(collect), (&mut ws as *mut Windows) as isize);
                        !ws.items.is_empty()
                    }) {
                        break p;
                    }
                }
                assert!(Instant::now() < deadline, "missing fixture group");
                sleep(Duration::from_millis(50));
            };
            let (id, born) = p.ids[0];
            assert!(checked(&p, id, born + 1, Action::End).is_none());
            assert!(checked(&p, std::process::id(), born, Action::End).is_none());
            let mut p = p;
            let path = p.path.clone();
            p.path = r"C:\wrong\feather-fixture.exe".into();
            assert_eq!(apply(&p, Action::End), 0);
            p.path = path;
            for &(id, born) in &p.ids {
                let h = checked(&p, id, born, Action::Normal).expect("identity check");
                assert_ne!(SetPriorityClass(h.0, NORMAL_PRIORITY_CLASS), 0);
            }
            crate::home::gaming::fixture_roundtrip(
                scan.groups.iter().find(|g| g.path == p.path).unwrap(),
            );
            let mut first = p.clone();
            first.ids.truncate(1);
            let before = first.lower_for_game();
            assert_eq!(before.count(), 1);
            let changed = p.lower_for_game();
            assert_eq!(changed.count(), 2);
            assert_eq!(changed.restore_game(), 2);
            assert_eq!(apply(&first, Action::Lower), 0);
            assert_eq!(before.restore_game(), 1);
            let mut stale = p.clone();
            stale.ids[0].1 += 1;
            assert_eq!(p.subset(&stale).unwrap().count(), 2);
            assert_eq!(apply(&p, Action::Lower), 3);
            assert_eq!(apply(&p, Action::Lower), 0);
            assert_eq!(apply(&p, Action::Normal), 3);
            let rest = p.ids.split_off(1);
            assert_eq!(p.close_for_game(), 1);
            let child = children.0.iter_mut().find(|c| c.id() == id).unwrap();
            assert!(child.wait().unwrap().success());
            assert_eq!(apply(&p, Action::End), 0);
            p.ids = rest;
            assert_eq!(apply(&p, Action::End), 2);
            for c in &mut children.0 {
                if c.id() != id {
                    assert_eq!(c.wait().unwrap().code(), Some(1))
                }
            }
            println!("Verified window close, priority changes and group termination on three disposable children.");
        }
    }
}
