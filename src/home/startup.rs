//! Read-only sign-in inventory. Never launch registered commands or resolve shortcuts.
use super::*;
use std::path::Path;
use windows_sys::Win32::{
    System::{Environment::ExpandEnvironmentStringsW, Registry::*},
    UI::Shell::*,
};
#[derive(Default)]
pub(crate) struct Startup {
    pub open: bool,
    pub settings: bool,
    items: Vec<Entry>,
    offset: usize,
    partial: bool,
}
struct Entry {
    name: String,
    target: Option<String>,
    source: &'static str,
}
impl Entry {
    fn running<'a>(&self, s: &'a Scan) -> Option<&'a Group> {
        let path = self.target.as_ref()?;
        if !Path::new(path).is_absolute() {
            return None;
        }
        s.groups.iter().find(|g| g.path.eq_ignore_ascii_case(path))
    }
    fn display(&self) -> &str {
        match self
            .target
            .as_deref()
            .and_then(|s| Path::new(s).file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "chrome.exe" => "Google Chrome",
            "firefox.exe" => "Mozilla Firefox",
            "canva.exe" => "Canva",
            "ealauncher.exe" => "EA app",
            "multiplayermanager.exe" => "Nox multi-instance manager",
            "mumunxmain.exe" => "MuMu Player",
            "robloxplayerbeta.exe" => "Roblox Player",
            "rtkauduservice64.exe" => "Realtek audio",
            "securityhealthsystray.exe" => "Windows Security notifications",
            "steelseriesggez.exe" => "SteelSeries GG",
            _ => &self.name,
        }
    }
    fn hint(&self, g: Option<&Group>) -> (&'static str, &'static str) {
        let exe = self
            .target
            .as_deref()
            .and_then(|p| Path::new(p).file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if g.is_some_and(|g| g.keep) {
            return ("Keep","You marked this app Always keep. Review its settings before changing sign-in behavior.");
        }
        match exe.as_str(){
"multiplayermanager.exe"|"mumunxmain.exe"=>("Optional","If you only use Android occasionally, start the emulator yourself when needed."),
"battle.net.exe"|"robloxplayerbeta.exe"|"ealauncher.exe"|"steam.exe"=>("Optional","Open the launcher when you play. Automatic game updates may wait until then."),
"canva.exe"=>("Optional","If you don’t need Canva at sign-in, open it yourself when you want to design."),
"update.exe" if self.name.eq_ignore_ascii_case("Discord")&&self.target.as_deref().is_some_and(|s|s.to_ascii_lowercase().ends_with(r"\discord\update.exe"))=>("Optional","Discord uses an updater to launch. You may miss notifications until you open Discord."),
"firefox.exe"|"chrome.exe"=>("Review","Check browser startup and session restore settings if you prefer opening it yourself."),
"securityhealthsystray.exe"|"securityhealth.exe"=>("Keep","Windows Security notifications help you see protection warnings."),
"rtkauduservice64.exe"|"rtkauduservice.exe"=>("Keep","Realtek audio features may depend on this. Check your microphone and sound setup."),
"steelseriesgg.exe"|"steelseriesggez.exe"=>("Check devices","Keep for Sonar audio, headset controls or macros. Review capture and lighting inside GG."),
"onedrive.exe"|"dropbox.exe"|"googledrivefs.exe"=>("Check sync","Disabling sign-in launch can delay uploads and backups until you start the app."),
"discord.exe"|"spotify.exe"|"telegram.exe"|"slack.exe"|"teams.exe"|"ms-teams.exe"|"brave.exe"|"msedge.exe"|"epicgameslauncher.exe"=>("Optional","If you only need this occasionally, consider opening it yourself after sign-in."),
_ if g.is_some_and(|g|g.keep||g.service.is_some()||matches!(g.kind,"Device"|"Security"|"Graphics"|"Windows"))=>("Keep","Check the owning software before changing startup for this component."),
_ if g.is_some_and(|g|g.need(0)==Need::Optional)=>("Review","If you don’t need this immediately after sign-in, review it in Windows Startup Apps."),
_ if self.target.is_none()=>("Check first","Shortcut or unresolved command. Verify its target in Windows before changing anything."),
_=>("Check first","Check which app owns this entry and what it does before changing it.")
}
    }
}
// Only keep the executable portion. Arguments can contain private data.
fn executable(s: &str) -> Option<String> {
    let s = s.trim_start();
    let path = if let Some(p) = s.strip_prefix('"') {
        p.split_once('"')?.0
    } else {
        let lower = s.to_ascii_lowercase();
        let end = lower
            .match_indices(".exe")
            .map(|(i, _)| i + 4)
            .find(|&n| s[n..].starts_with(char::is_whitespace) || n == s.len())?;
        &s[..end]
    };
    if !path.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    Some(path.to_owned())
}
fn expand(s: &[u16]) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let n = unsafe { ExpandEnvironmentStringsW(s.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) }
        as usize;
    if n == 0 || n > buf.len() {
        return None;
    }
    executable(&String::from_utf16_lossy(&buf[..n - 1]))
}
impl Startup {
    fn run_key(&mut self, root: HKEY, view: u32, source: &'static str) {
        unsafe {
            let mut key = null_mut();
            let code = RegOpenKeyExW(
                root,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
                0,
                KEY_QUERY_VALUE | view,
                &mut key,
            );
            if code == ERROR_FILE_NOT_FOUND {
                return;
            }
            if code != ERROR_SUCCESS {
                self.partial = true;
                return;
            }
            let mut name = vec![0u16; 16384];
            let mut data = vec![0u16; 32769];
            for index in 0..4096 {
                let mut count = name.len() as u32;
                let mut bytes = ((data.len() - 1) * 2) as u32;
                let mut ty = 0;
                let result = RegEnumValueW(
                    key,
                    index,
                    name.as_mut_ptr(),
                    &mut count,
                    null_mut(),
                    &mut ty,
                    data.as_mut_ptr().cast(),
                    &mut bytes,
                );
                if result == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if result != ERROR_SUCCESS {
                    self.partial = true;
                    if result == ERROR_MORE_DATA {
                        continue;
                    }
                    break;
                }
                if count == 0 || bytes < 2 || !matches!(ty, REG_SZ | REG_EXPAND_SZ) {
                    continue;
                }
                let n = bytes as usize / 2;
                data[n] = 0;
                if data[0] == 0 {
                    continue;
                }
                let target = expand(&data[..=n]);
                self.items.push(Entry {
                    name: String::from_utf16_lossy(&name[..count as usize]),
                    target,
                    source,
                });
            }
            RegCloseKey(key);
        }
    }
    fn folder(&mut self, id: u32, source: &'static str) {
        let mut path = [0u16; 260];
        if unsafe { SHGetFolderPathW(null_mut(), id as i32, null_mut(), 0, path.as_mut_ptr()) } != 0
        {
            self.partial = true;
            return;
        }
        let path =
            String::from_utf16_lossy(&path[..path.iter().position(|v| *v == 0).unwrap_or(260)]);
        let Ok(files) = std::fs::read_dir(path) else {
            self.partial = true;
            return;
        };
        for item in files {
            let Ok(file) = item else {
                self.partial = true;
                continue;
            };
            if !file.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let name = file.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let target = name
                .to_ascii_lowercase()
                .ends_with(".exe")
                .then(|| file.path().to_string_lossy().into_owned());
            self.items.push(Entry {
                name,
                target,
                source,
            });
        }
    }
    pub fn read(&mut self) {
        *self = Self {
            open: true,
            ..Default::default()
        };
        self.run_key(HKEY_CURRENT_USER, KEY_WOW64_64KEY, "Your account");
        self.run_key(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "All users");
        self.run_key(HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "All users · 32-bit");
        self.folder(CSIDL_STARTUP, "Your Startup folder");
        self.folder(CSIDL_COMMON_STARTUP, "Shared Startup folder");
        self.items
            .sort_by_cached_key(|e| (e.hint(None).0 != "Optional", e.display().to_lowercase()));
    }
    fn capacity(h: i32) -> usize {
        ((h - 264) / 83).max(1) as usize
    }
    pub fn input(&mut self, msg: u32, key: usize, x: i32, y: i32, w: i32, h: i32) {
        let click = msg == WM_LBUTTONDOWN;
        if (click && y < 60 && x < 152) || (msg == WM_KEYDOWN && key == 27) {
            self.open = false;
            return;
        }
        if (click && y < 60 && x >= w - 144) || (msg == WM_KEYDOWN && key == 116) {
            self.read();
            return;
        }
        if click && (h - 63..h - 18).contains(&y) && (24..277).contains(&x) {
            self.settings = true;
            return;
        }
        let page = Self::capacity(h);
        let delta = if msg == WM_MOUSEWHEEL {
            -((key >> 16) as i16 as isize).signum()
        } else if (click && y >= h - 65 && x >= w - 120) || (msg == WM_KEYDOWN && key == 34) {
            page as isize
        } else if (click && y >= h - 65 && x >= w - 230) || (msg == WM_KEYDOWN && key == 33) {
            -(page as isize)
        } else {
            0
        };
        self.offset = self
            .offset
            .saturating_add_signed(delta)
            .min(self.items.len().saturating_sub(page))
    }
    pub fn paint(
        &mut self,
        s: &Scan,
        w: i32,
        h: i32,
        fill: impl Fn(i32, i32, i32, i32, u32),
        draw: impl Fn(i32, i32, i32, i32, &str, u32, usize),
    ) {
        let button = |x, y, r, b, label: &str, color| {
            fill(x, y, r, b, color);
            draw(
                x + 13,
                y,
                r - 4,
                b - y,
                label,
                if color == MINT { INK } else { TEXT },
                1,
            )
        };
        draw(24, 9, 152, 52, "‹   Home", MINT, 1);
        draw(160, 9, w - 155, 52, "Startup apps", TEXT, 2);
        button(w - 144, 15, w - 24, 56, "Refresh", SOFT);
        let len = self.items.len();
        let page = Self::capacity(h);
        self.offset = self.offset.min(len.saturating_sub(page));
        let live = self.items.iter().filter(|e| e.running(s).is_some()).count();
        draw(
            24,
            68,
            w - 24,
            32,
            &format!(
                "{len} sign-in entries    •    {live} match running apps    •    {}",
                if self.partial {
                    "Some locations unavailable"
                } else {
                    "Run keys and Startup folders"
                }
            ),
            MINT,
            4,
        );
        draw(24,103,w-24,28,"An entry can be disabled or started manually. Check Windows Startup Apps for its On or Off setting.",TEXT,0);
        draw(24,131,w-24,28,"Services, scheduled tasks and some Store apps aren’t listed. Feather makes no startup changes.",MUTED,0);
        if len == 0 {
            draw(
                24,
                180,
                w - 24,
                38,
                "No entries found here. Open Windows Startup Apps for more.",
                TEXT,
                1,
            );
        }
        for (i, e) in self.items.iter().skip(self.offset).take(page).enumerate() {
            let y = 172 + 83 * i as i32;
            fill(24, y, w - 24, y + 78, PANEL);
            let g = e.running(s);
            let (label, tip) = e.hint(g);
            draw(40, y, w - 414, 29, e.display(), TEXT, 1);
            draw(w - 404, y, w - 224, 29, e.source, MUTED, 3);
            draw(
                w - 220,
                y,
                w - 39,
                29,
                label,
                if label == "Keep" { MINT } else { AMBER },
                1,
            );
            let state = if let Some(g) = g {
                format!("Running · {} private", memory(g.private))
            } else {
                "No verified match".into()
            };
            draw(
                40,
                y + 25,
                w - 38,
                24,
                &format!(
                    "{state}     /     {}",
                    e.target.as_deref().unwrap_or("Target not resolved")
                ),
                MUTED,
                0,
            );
            draw(40, y + 49, w - 41, 26, tip, TEXT, 0);
        }
        button(24, h - 63, 277, h - 18, "Open Windows Startup Apps", MINT);
        if len > 0 {
            draw(
                300,
                h - 64,
                w - 242,
                46,
                &format!(
                    "{}–{} of {len}",
                    self.offset + 1,
                    (self.offset + page).min(len)
                ),
                MUTED,
                0,
            )
        }
        if self.offset > 0 {
            button(w - 230, h - 63, w - 128, h - 18, "‹  Prev", SOFT)
        }
        if self.offset + page < len {
            button(w - 120, h - 63, w - 24, h - 18, "Next  ›", SOFT)
        }
    }
}
pub(crate) unsafe fn show_settings(hwnd: HWND) {
    if (ShellExecuteW(
        hwnd,
        w!("open"),
        w!("ms-settings:startupapps"),
        null_mut(),
        null_mut(),
        SW_SHOWNORMAL,
    ) as isize)
        <= 32
    {
        MessageBoxW(
            hwnd,
            w!("Open Windows Settings, then Apps, then Startup."),
            w!("Feather"),
            MB_OK,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_arguments_retained() {
        assert_eq!(
            executable(r#""C:\My App\Foo.EXE" --secret value"#).unwrap(),
            r"C:\My App\Foo.EXE"
        );
        assert_eq!(
            executable(r"C:\My App\Foo.exe --launch C:\Other.exe").unwrap(),
            r"C:\My App\Foo.exe"
        );
        assert!(executable("not-an-executable --launch").is_none());
    }
    #[test]
    fn updater_ownership_and_matching() {
        let mut e = Entry {
            name: "Discord".into(),
            target: Some(r"C:\Tools\Update.exe".into()),
            source: "Your account",
        };
        assert_eq!(e.hint(None).0, "Check first");
        e.target = Some(r"C:\Apps\Discord\Update.exe".into());
        assert_eq!(e.hint(None).0, "Optional");
        let mut s = Scan::default();
        s.groups.push(Group {
            path: r"C:\Tools\Update.exe".into(),
            ..Default::default()
        });
        assert!(e.running(&s).is_none());
        s.groups[0].path = r"c:\apps\discord\update.exe".into();
        assert!(e.running(&s).is_some());
    }
    #[test]
    fn inventory() {
        let mut st = Startup::default();
        st.read();
        println!(
            "Startup inventory: {} entries, partial={}",
            st.items.len(),
            st.partial
        );
        assert!(st.open);
        assert!(!st.settings);
        st.input(WM_KEYDOWN, 27, 0, 0, 900, 700);
        assert!(!st.open);
    }
}
