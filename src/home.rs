use super::*;
use crate::needs::Need;
pub(crate) mod gaming;
mod report;
pub(crate) mod startup;
const AMBER: u32 = 0x80cbff;
const BLUE: u32 = 0xffc895;
const SOFT: u32 = 0x44352a;
const ACTIVITIES: [&str; 5] = ["Everyday", "Gaming ›", "Work", "Creative", "Study"];
const LIST: i32 = 302;
const STEP: i32 = 56;
#[derive(Default)]
pub(super) struct Home {
    pub advanced: bool,
    pub(crate) activity: usize,
    report: bool,
    about: bool,
    meta: String,
    save_error: bool,
    only: bool,
    filter: Option<Need>,
    search: String,
    offset: usize,
    detail: Option<(String, String)>,
    reason: usize,
}
fn title(g: &Group) -> &str {
    match g.name.as_str() {
        "Gradle daemon" => "Gradle build tools",
        "memory compression" => "Windows memory management",
        "dcv2.exe" if g.kind == "Device" => "MSI Center",
        "cc_engine_x64.exe" if g.kind == "Device" => "MSI Center engine",
        "uihost.exe" if g.kind == "Security" => "McAfee WebAdvisor interface",
        "steam.exe" => "Steam",
        "steamwebhelper.exe" => "Steam web helper",
        "java.exe" | "Java host" => "Java applications",
        "msedgewebview2.exe" => "Embedded browser",
        "pwsh.exe" | "powershell.exe" => "PowerShell",
        "spotify.exe" => "Spotify",
        "vlc.exe" => "VLC media player",
        name => name,
    }
}
fn why(g: &Group, index: usize) -> String {
    if g.waiting {
        return "A window is waiting for input. Check for a prompt.".into();
    }
    if g.hidden {
        return "Windows is hiding this window. The process may remain in memory.".into();
    }
    if !g.review() || g.muted {
        return match g.kind {
            "Unclassified" => {
                "Feather doesn’t recognize this app. Leave it running if you’re unsure."
            }
            "Runtime" => "Other apps may use this background tool.",
            "Services" => "Windows runs many separate services under this name.",
            "Browser" => "Each tab or extension can use its own share of memory.",
            "Windows" | "Display" | "Desktop" | "Security" | "Graphics" => {
                "Helps keep your computer running."
            }
            "Terminal" => "Closing a command window could interrupt work.",
            _ if g.name == "Gradle daemon" => "Helps build Android apps and other software.",
            _ => g.note,
        }
        .into();
    }
    match g.findings[index % g.findings.len()].title {
        "Helper still running" => {
            "A helper is still running after the app that started it exited. This can be normal."
                .into()
        }
        "Gradle cluster" => format!(
            "{} build helpers are running together. Check whether a build is still active.",
            g.ids.len()
        ),
        "Missing parents" => format!(
            "{} helpers appear to have outlasted the apps that started them.",
            g.detached
        ),
        "Sustained CPU" => "Used at least 10% of your processor for 30 seconds or longer.".into(),
        "Sustained I/O" => "Has been moving a lot of data for at least 30 seconds.".into(),
        "High turnover" => "Several copies started and stopped in the last 30 seconds.".into(),
        "RAM growth" => "Memory use rose by at least 256 MiB in about a minute.".into(),
        "Rapid growth" => "The number of copies doubled or more in the last 30 seconds.".into(),
        _ => "Activity changed recently. Check Advanced for details.".into(),
    }
}
pub(crate) fn relevant(g: &Group, activity: usize) -> bool {
    match activity {
        1 => matches!(g.kind, "Gaming" | "Chat"),
        2 => matches!(
            g.kind,
            "Development" | "Editor" | "Browser" | "Assistant" | "Terminal" | "Sync"
        ),
        3 => matches!(g.kind, "Media" | "Editor" | "Sync"),
        4 => matches!(g.kind, "Browser" | "Assistant" | "Editor" | "Sync"),
        _ => false,
    }
}
pub(crate) fn can_close(g: &Group, activity: usize) -> bool {
    g.need(activity) == Need::Optional
        && g.name != "Gradle daemon"
        && g.kind != "Unclassified"
        && actions::Plan::for_window(g).is_some()
}
fn badge(g: &Group, activity: usize) -> (&'static str, u32) {
    if g.review() && !g.muted {
        ("Needs attention", AMBER)
    } else if g.keep {
        ("Always keep", MINT)
    } else if g.kind == "Unclassified" {
        ("Unknown", MUTED)
    } else if g.need(activity) == Need::Check {
        ("Check first", AMBER)
    } else if g.need(activity) == Need::Optional {
        ("Optional", BLUE)
    } else {
        ("Keep running", MINT)
    }
}
fn advice(g: &Group, activity: usize) -> &'static str {
    if g.waiting {
        return "Switch to the app and respond to any save or exit dialog before trying again.";
    }
    if g.hidden {
        return "No window is available to close here. Check other desktops or reopen the app to bring it forward.";
    }
    if g.keep {
        return "You chose Always keep. Feather will skip this app until you change that setting.";
    }
    if g.focused {
        return "This is the app currently in front. Finish your work before closing it.";
    }
    if g.service.is_some() || g.session_zero {
        return "Leave this service alone. Check its owning app’s settings if you no longer use the feature.";
    }
    if g.skip_game && activity == 1 {
        return "You excluded this app from Gaming Mode.";
    }
    if g.children.iter().any(|n| n == "Codex") {
        return "This app started Codex. Check for running assistant tasks before closing it.";
    }
    if relevant(g, activity) {
        return "This may help with your current activity. Keep it open while you need it.";
    }
    if g.name == "Gradle daemon" {
        return "Check your development tools for active builds. Stopping these helpers can interrupt a build.";
    }
    if g.kind == "Unclassified" {
        return "Check the file location in Advanced before deciding what to do.";
    }
    if g.need(activity) == Need::Check {
        return "A quiet helper may still be needed. Check the app that started it before acting.";
    }
    if g.need(activity) == Need::Optional && !can_close(g, activity) {
        match g.name.as_str(){
"MSI lighting helper"=>return "Open MSI Center, select Mystic Light and switch off lighting effects. The helper may stay open.",
"SteelSeries Moments"=>return "Open SteelSeries GG, select Moments and turn off capture. Leave Sonar running for audio.",
"SteelSeries Prism"=>return "Open SteelSeries GG, then Engine and Prism. Disable lighting effects for the devices you choose.",
"Nox multi-instance manager"=>return "Shut down devices in Nox first, then quit the manager from its window or tray icon.",
_=>{}
}
        return match g.kind {
            "Lighting" | "Capture" => {
                "Turn off the feature in the device app if unused. Leave device services running."
            }
            "Emulator" => "Save work in the virtual device and shut it down from its own controls.",
            _ => "If you are finished, save your work and quit from the app’s own menu.",
        };
    }
    if !can_close(g, activity) {
        return "Leave this running. Other apps or Windows may depend on it.";
    }
    match g.kind{
"Browser"=>"Save forms and finish downloads first. Closing the browser can close every open window.",
"Chat"=>"Closing the app may disconnect calls or stop notifications.",
"Gaming"=>"Finish your game first. Closing the launcher can interrupt a game or download.",
"Media"=>"Closing this app can stop playback or interrupt a recording.",
_=>"Save your work first. Closing all windows can interrupt unfinished tasks."
}
}
fn capacity(h: i32) -> usize {
    ((h - LIST - 50) / STEP).max(1) as usize
}
fn memory(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GiB", bytes as f64 / 1073741824.)
    } else {
        format!("{:.0} MiB", bytes as f64 / 1048576.)
    }
}
impl App {
    fn simple_list(&self) -> Vec<usize> {
        let groups = &self.scan.groups;
        let query = self.home.search.to_lowercase();
        let mut v: Vec<_> = (0..groups.len())
            .filter(|&i| {
                self.home
                    .filter
                    .is_none_or(|f| groups[i].need(self.home.activity) == f)
            })
            .filter(|&i| !self.home.only || (groups[i].review() && !groups[i].muted))
            .filter(|&i| {
                query.is_empty()
                    || title(&groups[i]).to_lowercase().contains(&query)
                    || groups[i].kind.to_lowercase().contains(&query)
                    || groups[i].name.to_lowercase().contains(&query)
            })
            .collect();
        v.sort_by_key(|&i| {
            std::cmp::Reverse(((groups[i].review() && !groups[i].muted), groups[i].ram))
        });
        v
    }
    fn simple_current(&self) -> Option<&Group> {
        let (name, path) = self.home.detail.as_ref()?;
        self.scan
            .groups
            .iter()
            .find(|g| &g.name == name && &g.path == path)
    }
    fn advanced(&mut self) {
        self.home.advanced = true;
        self.query.clear();
        self.alerts_only = false;
        self.sort_rows();
        self.selected = self.home.detail.clone();
        self.reason = 0;
        self.first = self.pos().unwrap_or(0)
    }
    pub(super) fn navigate(
        &mut self,
        msg: u32,
        key: usize,
        lp: isize,
        w: i32,
        h: i32,
    ) -> Option<actions::Plan> {
        let x = ((lp & 65535) as f64 / self.scale) as i32;
        let y = ((lp >> 16) as f64 / self.scale) as i32;
        if self.startup.open {
            self.startup.input(msg, key, x, y, w, h);
            return None;
        }
        if self.game.open {
            self.game_input(msg, key, x, y, w, h);
            return None;
        }
        let click = msg == WM_LBUTTONDOWN;
        let keydown = msg == WM_KEYDOWN;
        if self.home.advanced {
            if click
                && (w - 157..w - 18).contains(&x)
                && (h - FOOT + 6..h - FOOT + 42).contains(&y)
                && !self.failed
            {
                let g = &self.scan.groups[self.order[self.pos()?]];
                if can_close(g, self.home.activity) {
                    return actions::Plan::for_window(g);
                }
            }
            if (click && x >= w - 130 && (10..50).contains(&y)) || (keydown && key == 113) {
                self.home.advanced = false;
                self.home.report = false;
                self.home.about = false;
                self.home.detail = None;
            }
            return None;
        }
        if (click && x >= w - 161 && (12..54).contains(&y)) || (keydown && key == 113) {
            self.advanced();
            return None;
        }
        if keydown && key == 116 {
            self.refresh();
            return None;
        }
        if (keydown && key == 119)
            || (click && x >= w - 307 && x < w - 174 && (12..54).contains(&y))
        {
            self.paused = !self.paused;
            if !self.paused {
                self.refresh()
            }
            return None;
        }
        if (click && x >= w - 696 && x < w - 517 && (12..54).contains(&y))
            || (keydown && key == 115)
        {
            self.home.filter = if self.home.filter.is_some() {
                None
            } else {
                Some(Need::Optional)
            };
            self.home.only = false;
            self.home.search.clear();
            self.home.offset = 0;
            self.home.report = false;
            self.home.detail = None;
            self.home.about = false;
            return None;
        }
        if (click && x >= w - 507 && x < w - 318 && (12..54).contains(&y))
            || (keydown && key == 114)
        {
            self.home.report = !self.home.report;
            self.home.detail = None;
            self.home.about = false;
            return None;
        }
        if self.home.report && self.home.detail.is_none() {
            self.report_input(click, x, y, if keydown { key } else { 0 });
            return None;
        }
        if self.home.detail.is_some() {
            if click && (74..115).contains(&y) && x >= w - 233 {
                self.home.about = !self.home.about;
                self.home.save_error = false;
                if self.home.about {
                    self.home.meta = self
                        .simple_current()
                        .map(|g| insights::metadata(&g.path))
                        .unwrap_or_default()
                }
                return None;
            }
            if self.home.about {
                if (click && (73..117).contains(&y) && x < 225) || (keydown && key == 27) {
                    self.home.about = false
                } else if click && (h - 80..h - 36).contains(&y) {
                    let bit = if (48..247).contains(&x) {
                        1
                    } else if (261..490).contains(&x) {
                        2
                    } else {
                        return None;
                    };
                    let id = insights::preference_key(self.simple_current()?)?;
                    self.home.save_error = self.prefs.toggle(id, bit).is_err();
                    for g in &mut self.scan.groups {
                        self.prefs.assign(g)
                    }
                }
                return None;
            }
            if (click && (73..117).contains(&y) && x < 225) || (keydown && key == 27) {
                self.home.detail = None;
                return None;
            }
            if (keydown && key == 118) || (click && (228..270).contains(&y) && x > w - 206) {
                self.home.reason = self.home.reason.wrapping_add(1)
            }
            if click && (h - 84..h - 36).contains(&y) {
                if (46..230).contains(&x) {
                    self.home.detail = None
                } else if x >= w - 256 && x < w - 48 && !self.failed {
                    let g = self.simple_current()?;
                    if can_close(g, self.home.activity) {
                        return actions::Plan::for_window(g);
                    }
                }
            }
            return None;
        }
        if (click && (250..289).contains(&y) && (w - 402..w - 254).contains(&x))
            || (keydown && key == 121)
        {
            self.startup.read();
            return None;
        }
        if msg == WM_CHAR {
            match key {
                8 => {
                    self.home.search.pop();
                }
                27 => self.home.search.clear(),
                32..=65535 if self.home.search.len() < 80 => {
                    if let Some(c) = char::from_u32(key as u32) {
                        self.home.search.push(c)
                    }
                }
                _ => return None,
            }
            self.home.offset = 0;
            return None;
        }
        if click && (250..290).contains(&y) && x >= w - 92 && !self.home.search.is_empty() {
            self.home.search.clear();
            self.home.offset = 0;
            return None;
        }
        let list = self.simple_list();
        let size = capacity(h);
        if click && (194..234).contains(&y) && x >= 204 && x < w - 24 {
            if self.home.filter.is_some() {
                self.home.filter = Some(
                    [Need::Optional, Need::Keep, Need::Check]
                        [(((x - 204) * 3 / (w - 228)) as usize).min(2)],
                );
                self.home.offset = 0;
                self.home.search.clear();
                return None;
            }
            self.home.activity = (((x - 204) * 5 / (w - 228)) as usize).min(4);
            if self.home.activity == 1 {
                self.open_game()
            }
        } else if (click && (y >= 72 && y < 182 && x >= w - 24 - (w - 72) / 3))
            || (keydown && key == 117)
        {
            self.home.filter = None;
            self.home.only = !self.home.only;
            self.home.search.clear();
            self.home.offset = 0;
        } else if (keydown && key == 13)
            || click && y >= LIST && y < LIST + size as i32 * STEP && (24..w - 24).contains(&x)
        {
            if let Some(&i) = list.get(
                self.home.offset
                    + if keydown {
                        0
                    } else {
                        ((y - LIST) / STEP) as usize
                    },
            ) {
                let g = &self.scan.groups[i];
                if click
                    && (w - 168..w - 34).contains(&x)
                    && (8..44).contains(&((y - LIST) % STEP))
                    && !self.failed
                    && can_close(g, self.home.activity)
                {
                    return actions::Plan::for_window(g);
                }
                self.home.detail = Some((g.name.clone(), g.path.clone()));
                self.home.reason = 0;
            }
        } else {
            let delta = if msg == WM_MOUSEWHEEL {
                -((key >> 16) as i16 as isize).signum() * 2
            } else if (click && y >= h - 48 && x >= w - 117) || (keydown && key == 34) {
                size as isize
            } else if (click && y >= h - 48 && x >= w - 235) || (keydown && key == 33) {
                -(size as isize)
            } else {
                0
            };
            self.home.offset = self
                .home
                .offset
                .saturating_add_signed(delta)
                .min(list.len().saturating_sub(size));
        }
        None
    }
    pub(super) fn paint_home(
        &mut self,
        w: i32,
        h: i32,
        fill: impl Fn(i32, i32, i32, i32, u32),
        draw: impl Fn(i32, i32, i32, i32, &str, u32, usize),
    ) {
        if self.startup.open {
            self.startup.paint(&self.scan, w, h, fill, draw);
            return;
        }
        if self.game.open {
            self.paint_game(w, h, fill, draw);
            return;
        }
        let s = &self.scan;
        let button = |x, y, r, b, label: &str, active| {
            fill(x, y, r, b, if active { MINT } else { SOFT });
            draw(
                x + 15,
                y,
                r - 5,
                b - y,
                label,
                if active { INK } else { TEXT },
                1,
            );
        };
        draw(24, 4, 160, 55, "Feather", MINT, 2);
        button(
            w - 696,
            14,
            w - 517,
            52,
            if self.home.filter.is_some() {
                "Show all apps"
            } else {
                "What can I close?"
            },
            self.home.filter.is_some(),
        );
        if self.failed {
            draw(
                24,
                52,
                360,
                18,
                "Update failed · showing last scan",
                AMBER,
                3,
            );
        }
        button(
            w - 307,
            14,
            w - 174,
            52,
            if self.paused {
                "Resume"
            } else {
                "Pause updates"
            },
            false,
        );
        button(
            w - 507,
            14,
            w - 318,
            52,
            if self.home.report {
                "Back to overview"
            } else {
                "Why is my PC slow?"
            },
            true,
        );
        button(w - 161, 14, w - 24, 52, "Advanced   ›", false);
        if self.home.report && self.home.detail.is_none() {
            self.paint_report(w, h, &fill, &draw);
            return;
        }
        if self.home.detail.is_some() {
            draw(
                24,
                73,
                225,
                44,
                if self.home.about {
                    "‹   Back to advice"
                } else if self.home.report {
                    "‹   Back to report"
                } else {
                    "‹   Back to overview"
                },
                MINT,
                1,
            );
            button(
                w - 233,
                74,
                w - 24,
                114,
                if self.home.about {
                    "Show advice"
                } else {
                    "App info & settings"
                },
                false,
            );
            let Some(g) = self.simple_current() else {
                draw(
                    24,
                    138,
                    w - 24,
                    52,
                    "This app is no longer in the list.",
                    TEXT,
                    2,
                );
                return;
            };
            fill(24, 124, w - 24, h - 16, PANEL);
            let (state, tint) = badge(g, self.home.activity);
            draw(48, 136, w - 220, 46, title(g), TEXT, 2);
            draw(w - 200, 136, w - 36, 46, state, tint, 1);
            draw(
                48,
                181,
                w - 48,
                36,
                &format!(
                    "{} of memory in use      •      Processor   {}",
                    memory(g.ram.unwrap_or(0)),
                    pct(g.cpu)
                ),
                MUTED,
                0,
            );
            if self.home.about {
                let related = |names: &[String]| {
                    if names.is_empty() {
                        "None seen".to_string()
                    } else {
                        names.join(", ")
                    }
                };
                draw(
                    48,
                    213,
                    w - 48,
                    28,
                    &format!("File reports   •   {}   (unverified)", self.home.meta),
                    TEXT,
                    0,
                );
                draw(48, 241, w - 48, 28, &g.path, MUTED, 0);
                draw(
                    48,
                    269,
                    w - 48,
                    28,
                    &format!("Started by   •   {}", related(&g.parents)),
                    TEXT,
                    0,
                );
                draw(
                    48,
                    297,
                    w - 48,
                    28,
                    &format!("Launched   •   {}", related(&g.children)),
                    TEXT,
                    0,
                );
                draw(48,325,w-48,28,&format!("{} missing original parents. Launch links don’t prove the apps still need each other.",g.detached),MUTED,0);
                if h >= 560 {
                    draw(
                        48,
                        362,
                        w - 48,
                        30,
                        "Always keep blocks Feather’s controls. Muting hides alerts on Home only.",
                        MINT,
                        1,
                    );
                    draw(
                        48,
                        402,
                        w - 48,
                        30,
                        "Choices are saved on this PC for this app location. Click again to undo.",
                        MUTED,
                        0,
                    );
                }
                if insights::preference_key(g).is_some() {
                    button(
                        48,
                        h - 80,
                        247,
                        h - 36,
                        if g.keep {
                            "Always keep  •  On"
                        } else {
                            "Always keep  •  Off"
                        },
                        g.keep,
                    );
                    button(
                        261,
                        h - 80,
                        490,
                        h - 36,
                        if g.muted {
                            "Mute Home alerts  •  On"
                        } else {
                            "Mute Home alerts  •  Off"
                        },
                        g.muted,
                    );
                    if self.home.save_error {
                        draw(505, h - 80, w - 38, 44, "Couldn’t save changes", AMBER, 1)
                    }
                } else {
                    draw(
                        48,
                        h - 80,
                        w - 48,
                        44,
                        "Settings unavailable without a file path.",
                        MUTED,
                        0,
                    )
                }
                return;
            }
            draw(48, 225, w - 220, 38, "What’s happening?", MINT, 1);
            if g.findings.len() > 1 {
                button(
                    w - 206,
                    228,
                    w - 48,
                    264,
                    &format!(
                        "Next   {} of {}",
                        self.home.reason % g.findings.len() + 1,
                        g.findings.len()
                    ),
                    false,
                )
            }
            draw(48, 264, w - 44, 34, &why(g, self.home.reason), TEXT, 0);
            draw(
                48,
                306,
                w - 48,
                36,
                if !g.hidden
                    && !g.waiting
                    && !can_close(g, self.home.activity)
                    && g.need(self.home.activity) == Need::Optional
                {
                    "How to stop it"
                } else {
                    "What should I do?"
                },
                MINT,
                1,
            );
            draw(48, 341, w - 42, 34, advice(g, self.home.activity), TEXT, 0);
            draw(48, 375, w - 48, 27, &g.evidence(), BLUE, 0);
            if h > 545 {
                draw(
                    48,
                    392,
                    w - 48,
                    32,
                    &if can_close(g, self.home.activity) {
                        format!("A full exit could release about {} of private memory. Some background work may continue.",memory(g.private))
                    } else {
                        format!(
                            "{} of private memory. App info shows launch links and saved choices.",
                            memory(g.private)
                        )
                    },
                    MUTED,
                    0,
                );
                if h >= 585 && !g.children.is_empty() {
                    draw(
                        48,
                        436,
                        w - 48,
                        32,
                        &format!(
                            "Also launched {}. Check for unfinished work before closing.",
                            g.children.join(", ")
                        ),
                        AMBER,
                        0,
                    );
                }
            }
            button(48, h - 84, 230, h - 36, "Back to list", true);
            if !self.failed && can_close(g, self.home.activity) {
                button(w - 256, h - 84, w - 48, h - 36, "Close app…", false)
            }
            return;
        }
        let count = s.groups.iter().filter(|g| g.review() && !g.muted).count();
        let mem = if s.total > 0 {
            Some(s.used as f64 * 100. / s.total as f64)
        } else {
            None
        };
        let cw = (w - 72) / 3;
        for (i, (heading, metric, color)) in [
            ("Processor", s.busy, BLUE),
            ("Memory", mem, MINT),
            (
                "Worth reviewing",
                None,
                if count > 0 { AMBER } else { MINT },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 24 + i as i32 * (cw + 12);
            fill(x, 70, x + cw, 181, PANEL);
            draw(x + 18, 78, x + cw - 10, 27, heading, MUTED, 1);
            if i == 2 {
                draw(
                    x + 18,
                    103,
                    x + cw - 12,
                    42,
                    &if self.failed {
                        "Unavailable".into()
                    } else if count == 0 {
                        "No alerts".into()
                    } else {
                        format!("{count} to check")
                    },
                    color,
                    2,
                );
                draw(
                    x + 18,
                    144,
                    x + cw - 4,
                    27,
                    if self.home.only {
                        "Show all apps   ›"
                    } else {
                        "Review alerts   ›"
                    },
                    TEXT,
                    0,
                );
            } else {
                draw(
                    x + 18,
                    103,
                    x + 100,
                    40,
                    &metric.map_or("…".into(), |p| format!("{p:.0}%")),
                    TEXT,
                    2,
                );
                let sub = if i == 0 {
                    "in use".to_string()
                } else {
                    format!("{} used", memory(s.used))
                };
                draw(x + 101, 107, x + cw - 6, 36, &sub, MUTED, 0);
                fill(x + 18, 154, x + cw - 18, 160, SOFT);
                if let Some(v) = metric {
                    fill(
                        x + 18,
                        154,
                        x + 18 + ((cw - 36) as f64 * v.clamp(0., 100.) / 100.) as i32,
                        160,
                        color,
                    )
                }
            }
        }
        if let Some(filter) = self.home.filter {
            draw(24, 193, 204, 42, "Do I need this?", TEXT, 1);
            for (i, (f, label)) in [
                (Need::Optional, "Optional"),
                (Need::Keep, "Keep running"),
                (Need::Check, "Check first"),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 204 + (w - 228) * i as i32 / 3;
                let right = 204 + (w - 228) * (i + 1) as i32 / 3;
                let count = s
                    .groups
                    .iter()
                    .filter(|g| g.need(self.home.activity) == f)
                    .count();
                button(
                    x,
                    195,
                    right - 5,
                    233,
                    &format!("{label}   {count}"),
                    f == filter,
                )
            }
        } else {
            draw(24, 193, 204, 42, "What are you doing?", TEXT, 1);
            for (i, label) in ACTIVITIES.iter().enumerate() {
                let x = 204 + (w - 228) * i as i32 / 5;
                let r = 204 + (w - 228) * (i + 1) as i32 / 5;
                button(
                    x,
                    195,
                    r - 5,
                    233,
                    if i == 1 && self.game.active() {
                        "Gaming • On"
                    } else {
                        label
                    },
                    i == self.home.activity,
                );
            }
        }
        draw(
            24,
            241,
            w - 408,
            36,
            if let Some(f) = self.home.filter {
                match f {
                    Need::Optional => "Close only if you’re finished",
                    Need::Keep => "Leave these running",
                    Need::Check => "Check before making changes",
                }
            } else if self.home.only {
                "Needs attention"
            } else {
                "Apps and background tools"
            },
            TEXT,
            4,
        );
        draw(
            24,
            274,
            w - 408,
            23,
            if self.home.filter.is_some() {
                "Select a row for advice or use its button."
            } else if self.home.only {
                "Select an item to see what happened and what to do."
            } else {
                "Select an app for advice. Gaming previews changes."
            },
            MUTED,
            0,
        );
        button(w - 402, 250, w - 254, 289, "Startup apps   ›", false);
        fill(w - 243, 250, w - 24, 289, SOFT);
        if self.home.search.is_empty() {
            draw(w - 228, 250, w - 31, 39, "Type to find an app", MUTED, 0)
        } else {
            draw(w - 228, 250, w - 96, 39, &self.home.search, TEXT, 1);
            draw(w - 82, 250, w - 30, 39, "Clear", MINT, 1)
        }
        let list = self.simple_list();
        let capacity = capacity(h);
        self.home.offset = self.home.offset.min(list.len().saturating_sub(capacity));
        if list.is_empty() {
            draw(
                24,
                LIST,
                w - 24,
                46,
                if !self.home.search.is_empty() {
                    "No matches. Select Clear or press Esc to start over."
                } else if self.failed {
                    "Couldn’t refresh. Try again with F5."
                } else {
                    if self.home.filter.is_some() {
                        "No matching groups right now."
                    } else {
                        "No current alerts. Some checks need a minute of live updates."
                    }
                },
                MUTED,
                0,
            );
        }
        for (row, &idx) in list
            .iter()
            .skip(self.home.offset)
            .take(capacity)
            .enumerate()
        {
            let g = &s.groups[idx];
            let y = LIST + STEP * row as i32;
            let (state, color) = badge(g, self.home.activity);
            fill(24, y, w - 24, y + 52, PANEL);
            fill(24, y + 9, 28, y + 43, color);
            draw(42, y + 1, w - 411, 26, title(g), TEXT, 1);
            draw(42, y + 24, w - 411, 25, &why(g, 0), MUTED, 0);
            draw(
                w - 402,
                y,
                w - 312,
                52,
                &memory(g.ram.unwrap_or(0)),
                TEXT,
                1,
            );
            draw(w - 304, y, w - 171, 52, state, color, 1);
            let close = !self.failed && can_close(g, self.home.activity);
            let how = g.need(self.home.activity) == Need::Optional && !self.failed;
            let caption = if close {
                "Close app…"
            } else if g.waiting {
                "Check prompt"
            } else if g.hidden {
                "Hidden • info"
            } else if how {
                "How to stop"
            } else {
                "Details   ›"
            };
            fill(
                w - 168,
                y + 8,
                w - 34,
                y + 44,
                if close { AMBER } else { SOFT },
            );
            draw(
                w - 153,
                y + 8,
                w - 35,
                36,
                caption,
                if close { INK } else { TEXT },
                1,
            );
        }
        let end = (self.home.offset + capacity).min(list.len());
        draw(
            24,
            h - 47,
            w - 245,
            40,
            &format!(
                "{}–{} of {}     •     Feather uses {}",
                if list.is_empty() {
                    0
                } else {
                    self.home.offset + 1
                },
                end,
                list.len(),
                memory(s.own)
            ),
            MUTED,
            0,
        );
        if self.home.offset > 0 {
            button(w - 235, h - 45, w - 125, h - 7, "‹  Previous", false)
        }
        if end < list.len() {
            button(w - 117, h - 45, w - 24, h - 7, "Next  ›", false)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> App {
        let mut a = App {
            scale: 1.,
            ..Default::default()
        };
        a.scan.groups = vec![
            Group {
                name: "Brave".into(),
                kind: "Browser",
                path: r"C:\Apps\brave.exe".into(),
                visible: true,
                ram: Some(12345),
                ids: vec![(42, 23)],
                born: vec![500],
                ..Default::default()
            },
            Group {
                name: "Gradle daemon".into(),
                kind: "Development",
                path: r"C:\JDK\java.exe".into(),
                findings: vec![watch::Finding {
                    title: "Gradle cluster",
                    detail: String::new(),
                }],
                ids: vec![(44, 22); 12],
                born: vec![12; 12],
                ..Default::default()
            },
            Group {
                name: "Other".into(),
                kind: "Unclassified",
                ..Default::default()
            },
        ];
        a
    }
    fn click(a: &mut App, x: isize, y: isize) -> Option<actions::Plan> {
        a.navigate(WM_LBUTTONDOWN, 0, (y << 16) + x, 960, 680)
    }
    #[test]
    fn advice_does_not_apply_actions() {
        let mut a = sample();
        assert!(!a.home.advanced);
        assert_eq!(a.simple_list()[0], 1);
        assert_eq!(badge(&a.scan.groups[0], 0).0, "Optional");
        assert_eq!(badge(&a.scan.groups[2], 0).0, "Unknown");
        assert!(click(&mut a, 530, 212).is_none());
        assert_eq!(badge(&a.scan.groups[0], a.home.activity).0, "Keep running");
        assert!(click(&mut a, 36, 318).is_none());
        assert!(why(a.simple_current().unwrap(), 0).contains("12 build helpers"));
        assert!(click(&mut a, 801, 612).is_none());
        assert!(click(&mut a, 865, 28).is_none());
        assert!(a.home.advanced);
        assert_eq!(a.selected.as_ref().unwrap().0, "Gradle daemon");
        assert!(click(&mut a, 870, 29).is_none());
        assert!(!a.home.advanced);
    }
    #[test]
    fn row_close_is_a_preview_only() {
        let mut a = sample();
        assert!(click(&mut a, 840, (LIST + STEP + 20) as isize).is_some());
        assert!(a.home.detail.is_none());
        click(&mut a, 60, (LIST + STEP + 20) as isize);
        click(&mut a, 880, 33);
        assert!(click(&mut a, 844, 540).is_some());
        click(&mut a, 880, 33);
        a.scan.groups[0].visible = false;
        assert!(click(&mut a, 840, (LIST + STEP + 20) as isize).is_none());
        assert!(a.home.detail.is_some());
    }
    #[test]
    fn filter_by_need() {
        let mut a = sample();
        assert!(click(&mut a, 350, 30).is_none());
        assert_eq!(a.simple_list(), vec![0]);
        click(&mut a, 525, 213);
        assert_eq!(a.simple_list(), vec![1]);
        click(&mut a, 821, 213);
        assert_eq!(a.simple_list(), vec![2]);
        click(&mut a, 350, 30);
        assert_eq!(a.simple_list().len(), 3);
    }
    #[test]
    fn filter_and_review() {
        let mut a = sample();
        click(&mut a, 842, 124);
        assert_eq!(a.simple_list(), vec![1]);
        click(&mut a, 842, 124);
        for c in "brav".chars() {
            a.navigate(WM_CHAR, c as usize, 0, 960, 680);
        }
        assert_eq!(a.simple_list(), vec![0]);
        assert!(click(&mut a, 77, 320).is_none());
        assert!(click(&mut a, 810, 612).is_some());
        a.failed = true;
        assert!(click(&mut a, 810, 612).is_none());
        a.failed = false;
        a.scan.groups.clear();
        assert!(click(&mut a, 810, 612).is_none());
    }
}
