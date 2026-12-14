//! Observations help explain the recommendations. None grant process-control rights.
use crate::scan::Group;
use std::{
    collections::{HashMap, HashSet},
    ptr::null_mut,
};
use windows_sys::Win32::{Foundation::*, System::Services::*, UI::WindowsAndMessaging::*};

#[derive(Default)]
struct Desktop {
    visible: HashSet<u32>,
    hidden: HashSet<u32>,
    waiting: HashSet<u32>,
}
#[derive(PartialEq, Eq, Debug)]
pub(crate) enum WindowState {
    Ready,
    Hidden,
    Waiting,
    Other,
}
// IsWindowVisible alone also includes cloaked windows retained by Windows.
pub(crate) unsafe fn state(hwnd: HWND) -> WindowState {
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    if IsWindowVisible(hwnd) == 0
        || !GetWindow(hwnd, GW_OWNER).is_null()
        || GetWindowTextLengthW(hwnd) == 0
    {
        return WindowState::Other;
    }
    let mut cloak = 0u32;
    let result = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloak as *mut u32).cast(),
        4,
    );
    if result != 0 || cloak != 0 {
        WindowState::Hidden
    } else if windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(hwnd) == 0 {
        WindowState::Waiting
    } else {
        WindowState::Ready
    }
}
unsafe extern "system" fn visit(hwnd: HWND, arg: LPARAM) -> i32 {
    let d = &mut *(arg as *mut Desktop);
    let set = match state(hwnd) {
        WindowState::Ready => &mut d.visible,
        WindowState::Hidden => &mut d.hidden,
        WindowState::Waiting => &mut d.waiting,
        WindowState::Other => return 1,
    };
    let mut pid = 0;
    if GetWindowThreadProcessId(hwnd, &mut pid) != 0 {
        set.insert(pid);
    }
    1
}
fn services() -> HashMap<u32, String> {
    let mut found = HashMap::new();
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_ENUMERATE_SERVICE);
        if scm.is_null() {
            return found;
        }
        let mut buf = vec![0u64; 32768];
        let size = buf.len() * 8;
        let (mut needed, mut count, mut resume) = (0, 0, 0);
        if EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_ACTIVE,
            buf.as_mut_ptr().cast(),
            size as u32,
            &mut needed,
            &mut count,
            &mut resume,
            null_mut(),
        ) != 0
        {
            let base = buf.as_ptr() as usize;
            let entries = std::slice::from_raw_parts(
                buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                (count as usize).min(size / std::mem::size_of::<ENUM_SERVICE_STATUS_PROCESSW>()),
            );
            for entry in entries {
                let pid = entry.ServiceStatusProcess.dwProcessId;
                let p = entry.lpDisplayName as usize;
                if pid == 0 || p < base || p >= base + size || p % 2 != 0 {
                    continue;
                }
                let name = std::slice::from_raw_parts(
                    entry.lpDisplayName,
                    ((base + size - p) / 2).min(100),
                );
                let name = String::from_utf16_lossy(
                    &name[..name.iter().position(|&x| x == 0).unwrap_or(name.len())],
                );
                found.entry(pid).or_insert(name);
            }
        }
        CloseServiceHandle(scm);
    }
    found
}

pub fn msi_center(path: &str) -> bool {
    let path = path.to_lowercase();
    path.ends_with(r"\dcv2\dcv2.exe")
        && (path.contains(r"\windowsapps\9426micro-starinternation.msicenter_")
            || path.contains(r"\msi\msi center\"))
}
pub fn observe(groups: &mut [Group]) {
    let services = services();
    let mut windows = Desktop::default();
    let foreground = unsafe {
        EnumWindows(Some(visit), (&mut windows as *mut Desktop) as isize);
        let mut id = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut id);
        id
    };
    for g in groups.iter_mut() {
        g.visible = g.ids.iter().any(|p| windows.visible.contains(&p.0));
        g.waiting = g.ids.iter().any(|p| windows.waiting.contains(&p.0));
        g.hidden = !g.visible && !g.waiting && g.ids.iter().any(|p| windows.hidden.contains(&p.0));
        g.focused = g.ids.iter().any(|p| p.0 == foreground);
        g.service = g.ids.iter().find_map(|p| services.get(&p.0).cloned());
        if g.ids.iter().any(|p| p.0 == std::process::id()) {
            g.kind = "Monitor";
            g.note = "This is Feather. Close its window to exit.";
        }
        if g.kind == "Unclassified" {
            if let Some(name) = &g.service {
                g.kind = "Services";
                g.note = "Windows lists this as a service. Manage it through the owning app.";
                g.name = format!("{name} ({})", g.name);
            } else if g.name.starts_with("codex-command-runner-") && g.name.ends_with(".exe") {
                g.kind = "Helper";
                g.note = "Codex command helper. Leave active development tasks running.";
            } else if g.name == "extension-host.exe"
                && g.path.to_lowercase().contains(r"\.codex\plugins\")
            {
                g.kind = "Helper";
                g.note = "A Codex extension may need this tool while a task is running.";
            }
        }
    }
}
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Need {
    Optional,
    Keep,
    Check,
}
impl Group {
    pub fn need(&self, activity: usize) -> Need {
        use Need::*;
        if self.keep
            || self.focused
            || self.service.is_some()
            || self.session_zero
            || self.skip_game && activity == 1
        {
            return Keep;
        }
        if self.kind == "Unclassified" {
            return Check;
        }
        if self.children.iter().any(|n| {
            matches!(
                n.as_str(),
                "Codex" | "Gradle daemon" | "Cargo build manager" | "Steam" | "steam.exe"
            )
        }) {
            return Keep;
        }
        if crate::home::relevant(self, activity) {
            return Keep;
        }
        match self.kind {
            "Lighting" | "Capture" | "Desktop app" | "Emulator" => Optional,
            "Browser" | "Media" | "Assistant" | "Editor" | "Chat" => Optional,
            "Development" if self.name == "Visual Studio Code" => Optional,
            "Runtime" | "Helper" | "Development"
                if self.detached > 0
                    && self.parents.is_empty()
                    && !self.visible
                    && self.quiet >= 60. =>
            {
                Check
            }
            _ => Keep,
        }
    }
    pub fn evidence(&self) -> String {
        if let Some(name) = &self.service {
            return format!("Registered service   •   {name}");
        }
        if self.focused {
            return "Currently in front. Finish your task before closing.".into();
        }
        let window = if self.hidden {
            "Windows hides the app window"
        } else if self.waiting {
            "Check for an open dialog"
        } else if self.visible {
            "Window detected"
        } else if self.session_zero {
            "System session"
        } else {
            "No main window detected"
        };
        let usage = if self.quiet >= 60. {
            "Little activity for at least a minute".into()
        } else if let Some(cpu) = self.cpu {
            format!("Processor {cpu:.1}%")
        } else {
            "Measuring activity".into()
        };
        format!("{window}   •   {usage}   •   {} processes", self.ids.len())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_location_matters() {
        assert!(msi_center(
            r"C:\Program Files\WindowsApps\9426MICRO-STARINTERNATION.MSICenter_2.0_x64\DCv2\DCv2.exe"
        ));
        assert!(!msi_center(r"C:\temp\DCv2\DCv2.exe"));
    }
    #[test]
    fn silence_does_not_make_a_service_optional() {
        let mut g = Group {
            kind: "Browser",
            quiet: 300.,
            ..Default::default()
        };
        assert_eq!(g.need(0), Need::Optional);
        assert_eq!(g.need(2), Need::Keep);
        g.service = Some("Background transfer".into());
        assert_eq!(g.need(0), Need::Keep);
        g.service = None;
        g.session_zero = true;
        assert_eq!(g.need(0), Need::Keep);
        g.session_zero = false;
        g.kind = "Unclassified";
        assert_eq!(g.need(0), Need::Check);
        g.kind = "Helper";
        g.detached = 1;
        assert_eq!(g.need(0), Need::Check);
        g.parents.push("Editor".into());
        assert_eq!(g.need(0), Need::Keep);
    }
}
