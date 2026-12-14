#![windows_subsystem = "windows"]
#[cfg(not(target_arch = "x86_64"))]
compile_error!("Feather currently supports x64 Windows only.");
mod actions;
mod home;
mod insights;
mod needs;
mod scan;
mod watch;
use scan::*;
use std::{cell::RefCell, mem::zeroed, ptr::null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};
const INK: u32 = 0x211914;
const PANEL: u32 = 0x30251e;
const TEXT: u32 = 0xfff7ef;
const MUTED: u32 = 0xcbb6a3;
const MINT: u32 = 0xb1e962;
const TOP: i32 = 148;
const ROW: i32 = 32;
const FOOT: i32 = 164;
fn mb(n: u64) -> String {
    format!("{:.1} MiB", n as f64 / 1048576.)
}
fn pct(n: Option<f64>) -> String {
    n.map_or("…".into(), |v| format!("{v:.1}%"))
}
#[derive(Default)]
struct App {
    prefs: insights::Preferences,
    home: home::Home,
    game: home::gaming::Gaming,
    startup: home::startup::Startup,
    scan: Scan,
    order: Vec<usize>,
    sort: usize,
    query: String,
    paused: bool,
    alerts_only: bool,
    reason: usize,
    failed: bool,
    first: usize,
    selected: Option<(String, String)>,
    scale: f64,
}
thread_local! {static APP:RefCell<App>=RefCell::new(App{sort:4,scale:1.,..Default::default()});}
fn columns(width: i32) -> [i32; 7] {
    [
        22,
        width - 564,
        width - 408,
        width - 314,
        width - 224,
        width - 108,
        width - 14,
    ]
}
impl App {
    fn refresh(&mut self) {
        self.failed = !self.scan.update();
        for g in &mut self.scan.groups {
            self.prefs.assign(g)
        }
        self.sort_rows()
    }
    fn sort_rows(&mut self) {
        let groups = &self.scan.groups;
        let q = self.query.to_lowercase();
        self.order = (0..groups.len())
            .filter(|&i| {
                let g = &groups[i];
                if self.alerts_only && !g.review() {
                    return false;
                }
                q.is_empty()
                    || g.findings
                        .iter()
                        .any(|f| f.title.to_lowercase().contains(&q))
                    || g.name.to_lowercase().contains(&q)
                    || g.kind.to_lowercase().contains(&q)
                    || g.path.to_lowercase().contains(&q)
                    || g.ids.iter().any(|p| p.0.to_string() == q)
            })
            .collect();
        self.order.sort_by(|&i, &j| {
            let (a, b) = (&groups[i], &groups[j]);
            match self.sort {
                0 => a.name.cmp(&b.name),
                1 => a.kind.cmp(b.kind),
                2 => b.ids.len().cmp(&a.ids.len()),
                3 => b
                    .cpu
                    .partial_cmp(&a.cpu)
                    .unwrap_or(std::cmp::Ordering::Equal),
                4 => b.ram.cmp(&a.ram),
                _ => b.io.partial_cmp(&a.io).unwrap_or(std::cmp::Ordering::Equal),
            }
            .then(a.name.cmp(&b.name))
        });
        self.first = self.first.min(self.order.len().saturating_sub(1))
    }
    fn pick(&mut self, i: usize) {
        self.reason = 0;
        self.selected = self.order.get(i).map(|&k| {
            let g = &self.scan.groups[k];
            (g.name.clone(), g.path.clone())
        })
    }
    fn pos(&self) -> Option<usize> {
        let (n, p) = self.selected.as_ref()?;
        self.order.iter().position(|&i| {
            let g = &self.scan.groups[i];
            g.name == *n && g.path == *p
        })
    }
    fn toggle_alerts(&mut self) {
        self.alerts_only = !self.alerts_only;
        self.first = 0;
        self.sort_rows();
        self.pick(0);
    }
    fn input(&mut self, msg: u32, key: usize, lp: isize, width: i32, height: i32, rows: usize) {
        match msg {
            WM_LBUTTONDOWN => {
                let x = ((lp & 65535) as f64 / self.scale) as i32;
                let y = ((lp >> 16) as f64 / self.scale) as i32;
                if (65..107).contains(&y) && x >= width - 144 {
                    self.paused = !self.paused
                } else if (65..107).contains(&y) && x >= width - 316 {
                    self.toggle_alerts()
                } else if (height - FOOT + 94..height - FOOT + 126).contains(&y) {
                    self.reason = self.reason.wrapping_add(1)
                } else if (112..TOP).contains(&y) {
                    self.sort = columns(width)[..6]
                        .iter()
                        .rposition(|&v| v <= x)
                        .unwrap_or(0);
                    self.first = 0;
                    self.sort_rows()
                } else if (TOP..TOP + rows as i32 * ROW).contains(&y) {
                    self.pick(self.first + ((y - TOP) / ROW) as usize)
                }
            }
            WM_MOUSEWHEEL => {
                self.first = self
                    .first
                    .saturating_add_signed(-3 * ((key >> 16) as i16 as isize) / 120)
            }
            WM_CHAR => {
                match key {
                    8 => {
                        self.query.pop();
                    }
                    27 => self.query.clear(),
                    32..=65535 if self.query.len() < 100 => {
                        if let Some(c) = char::from_u32(key as u32) {
                            self.query.push(c)
                        }
                    }
                    _ => return,
                }
                self.first = 0;
                self.selected = None;
                self.sort_rows()
            }
            WM_KEYDOWN => match key {
                116 => self.refresh(),
                117 => self.toggle_alerts(),
                118 => self.reason = self.reason.wrapping_add(1),
                119 => self.paused = !self.paused,
                33 | 34 | 35 | 36 | 38 | 40 => {
                    let old = self.pos().unwrap_or(self.first);
                    let i = match key {
                        33 => old.saturating_sub(rows),
                        34 => old + rows,
                        35 => self.order.len(),
                        36 => 0,
                        38 => old.saturating_sub(1),
                        _ => old + 1,
                    }
                    .min(self.order.len().saturating_sub(1));
                    self.pick(i);
                    self.first = self.first.min(i).max((i + 1).saturating_sub(rows))
                }
                _ => {}
            },
            _ => {}
        }
        self.first = self.first.min(self.order.len().saturating_sub(rows))
    }
    unsafe fn paint(&mut self, dc: HDC, width: i32, height: i32, rows: usize) {
        let scale = self.scale;
        let px = |x: i32| (x as f64 * scale).round() as i32;
        let rect = |x, y, r, b| RECT {
            left: px(x),
            top: px(y),
            right: px(r),
            bottom: px(b),
        };
        let fill = |x, y, r, b, c| {
            let brush = CreateSolidBrush(c);
            FillRect(dc, &rect(x, y, r, b), brush);
            DeleteObject(brush);
        };
        fill(0, 0, width + 2, height + 2, INK);
        let fonts =
            [(14, 400), (14, 600), (24, 700), (12, 600), (18, 600)].map(|(size, weight)| {
                CreateFontW(
                    -px(size),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Segoe UI"),
                )
            });
        let prior = SelectObject(dc, fonts[0]);
        SetBkMode(dc, TRANSPARENT as i32);
        let draw = |x, y, r, h, s: &str, color, font: usize| {
            SelectObject(dc, fonts[font]);
            SetTextColor(dc, color);
            let buf: Vec<u16> = s.encode_utf16().collect();
            DrawTextW(
                dc,
                buf.as_ptr(),
                buf.len() as i32,
                &mut rect(x, y, r, y + h),
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        };
        if !self.home.advanced {
            self.paint_home(width, height, fill, draw);
            SelectObject(dc, prior);
            for f in fonts {
                DeleteObject(f);
            }
            return;
        }
        draw(22, 6, 155, 49, "Feather", MINT, 2);
        let s = &self.scan;
        fill(width - 130, 10, width - 20, 50, MINT);
        draw(width - 113, 10, width - 20, 40, "‹   Home", INK, 1);
        draw(155,10,width-135,44,&format!("{} processes     /     {} groups          CPU   {}          RAM   {:.1} / {:.1} GiB",s.count,s.groups.len(),pct(s.busy),s.used as f64/1073741824.,s.total as f64/1073741824.),TEXT,1);
        fill(20, 65, width - 328, 105, PANEL);
        draw(
            34,
            65,
            width - 335,
            40,
            &if self.query.is_empty() {
                "Type to search apps, paths, categories or PID".into()
            } else {
                format!("Search    {}      ·      Esc to clear", self.query)
            },
            if self.query.is_empty() { MUTED } else { TEXT },
            0,
        );
        let alerts = s.groups.iter().filter(|g| g.review()).count();
        let amber = 0x80cbff;
        fill(
            width - 316,
            65,
            width - 154,
            105,
            if self.alerts_only { amber } else { PANEL },
        );
        draw(
            width - 299,
            65,
            width - 155,
            40,
            &if self.alerts_only {
                "Show all    F6".to_owned()
            } else {
                format!("Alerts   {alerts}     F6")
            },
            if self.alerts_only {
                INK
            } else if alerts > 0 {
                amber
            } else {
                TEXT
            },
            1,
        );
        fill(width - 142, 65, width - 20, 105, MINT);
        draw(
            width - 124,
            65,
            width - 21,
            40,
            if self.paused {
                "Resume   F8"
            } else {
                "Pause    F8"
            },
            INK,
            1,
        );
        let col = columns(width);
        for (i, label) in ["APPLICATION", "CATEGORY", "COUNT", "CPU", "RAM", "I/O / s"]
            .iter()
            .enumerate()
        {
            let active = i == self.sort;
            draw(
                col[i],
                112,
                col[i + 1],
                34,
                &format!(
                    "{label}{}",
                    if active {
                        if i < 2 {
                            "  ↑"
                        } else {
                            "  ↓"
                        }
                    } else {
                        ""
                    }
                ),
                if active { MINT } else { MUTED },
                3,
            )
        }
        let current = self.pos();
        self.first = self.first.min(self.order.len().saturating_sub(rows));
        for (i, &k) in self.order.iter().enumerate().skip(self.first).take(rows) {
            let g = &s.groups[k];
            let y = TOP + (i - self.first) as i32 * ROW;
            if Some(i) == current {
                fill(14, y, width - 12, y + ROW, 0x493e22);
                fill(14, y, 17, y + ROW, MINT)
            } else if i % 2 == 0 {
                fill(14, y, width - 12, y + ROW, PANEL)
            }
            let rate = g.io.map_or("…".into(), |b| {
                if b >= 1048576. {
                    format!("{:.1} MiB", b / 1048576.)
                } else {
                    format!("{:.0} KiB", b / 1024.)
                }
            });
            for (j, v) in [
                g.name.clone(),
                if let Some(f) = g.findings.first() {
                    if g.findings.len() > 1 {
                        format!("{} +{}", f.title, g.findings.len() - 1)
                    } else {
                        f.title.into()
                    }
                } else {
                    g.kind.into()
                },
                g.ids.len().to_string(),
                pct(g.cpu),
                mb(g.ram.unwrap_or(0)),
                rate,
            ]
            .iter()
            .enumerate()
            {
                draw(
                    col[j],
                    y,
                    col[j + 1] - 6,
                    ROW,
                    v,
                    if g.review() {
                        0x80cbff
                    } else if j == self.sort {
                        MINT
                    } else if j == 1 {
                        MUTED
                    } else {
                        TEXT
                    },
                    if j == 0 { 1 } else { 0 },
                );
            }
        }
        if self.order.is_empty() {
            draw(
                24,
                TOP,
                width,
                48,
                if self.alerts_only && self.query.is_empty() {
                    "No current alerts. Trend checks need up to 60s of live samples."
                } else {
                    "No matches. Press Esc to clear the filter."
                },
                MUTED,
                0,
            )
        }
        if self.order.len() > rows {
            let top = TOP + (self.first * ROW as usize * rows / self.order.len()) as i32;
            fill(
                width - 8,
                top,
                width - 4,
                top + ((ROW as usize * rows * rows / self.order.len()) as i32).max(4),
                MINT,
            )
        }
        let y = height - FOOT;
        fill(0, y, width, y + 128, PANEL);
        if let Some(i) = current {
            let g = &s.groups[self.order[i]];
            let close = !self.failed && home::can_close(g, self.home.activity);
            if close {
                fill(width - 157, y + 6, width - 18, y + 42, 0x80cbff);
                draw(width - 140, y + 6, width - 20, 36, "Close app…", INK, 1)
            }
            let limit = if close { width - 164 } else { width - 16 };
            draw(
                22,
                y + 4,
                limit,
                30,
                &format!("{}     /     {}", g.name, g.note),
                TEXT,
                1,
            );
            draw(22, y + 34, limit, 26, &g.path, MUTED, 0);
            if g.review() {
                let index = self.reason % g.findings.len();
                let f = &g.findings[index];
                draw(
                    22,
                    y + 94,
                    width - 14,
                    30,
                    &format!(
                        "{}{}    {}",
                        f.title,
                        if g.findings.len() > 1 {
                            format!("   F7 next ({}/{})", index + 1, g.findings.len())
                        } else {
                            String::new()
                        },
                        f.detail
                    ),
                    amber,
                    1,
                );
            } else {
                draw(
                    22,
                    y + 94,
                    width - 14,
                    30,
                    &format!(
                        "{}    /    {} without a live original parent. Parent exit can be normal.",
                        g.kind, g.detached
                    ),
                    MUTED,
                    0,
                );
            }
            let ids = g
                .ids
                .iter()
                .take(12)
                .map(|(pid, pp)| format!("{pid} / {pp}"))
                .collect::<Vec<_>>()
                .join("     ");
            draw(
                22,
                y + 60,
                width - 16,
                28,
                &format!(
                    "PID / parent ID      {ids}{}",
                    if g.ids.len() > 12 { "   …" } else { "" }
                ),
                MUTED,
                0,
            )
        } else {
            draw(
                22,
                y + 10,
                width,
                36,
                "Select an application to inspect its path, process IDs and guidance.",
                TEXT,
                1,
            );
            draw(22,y+45,width,32,"Click a heading to sort. Use the wheel or arrow keys to browse. F5 refreshes once.",MUTED,0);
            draw(
                22,
                y + 80,
                width,
                32,
                "F6 filters flagged groups. F7 cycles through evidence for the selected group.",
                MINT,
                0,
            );
        }
        let status = if self.failed {
            "Scan failed"
        } else if self.paused {
            "Paused"
        } else {
            "Live · 5s"
        };
        draw(
            22,
            height - 36,
            width - 355,
            36,
            &format!(
                "{status}     /     Matches  {}     /     {alerts} flagged groups",
                self.order.len()
            ),
            if alerts > 0 || self.failed {
                0x80cbff
            } else {
                MUTED
            },
            3,
        );
        let ready = !self.failed
            && current
                .is_some_and(|i| actions::Plan::from_group(&s.groups[self.order[i]]).is_some());
        fill(
            width - 347,
            height - 33,
            width - 203,
            height - 3,
            if ready { MINT } else { PANEL },
        );
        draw(
            width - 332,
            height - 33,
            width - 204,
            30,
            if ready {
                "Actions   F9"
            } else if current
                .is_some_and(|i| home::can_close(&s.groups[self.order[i]], self.home.activity))
            {
                "Window only"
            } else if current.is_some() {
                "Read only"
            } else {
                "Select a row"
            },
            if ready { INK } else { MUTED },
            1,
        );
        draw(
            width - 185,
            height - 36,
            width,
            36,
            &format!("Feather   {}", mb(s.own)),
            MINT,
            3,
        );
        SelectObject(dc, prior);
        for f in fonts {
            DeleteObject(f);
        }
    }
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            APP.with(|a| {
                let mut a = a.borrow_mut();
                a.prefs = insights::Preferences::load();
                a.scale = GetDpiForWindow(hwnd) as f64 / 96.;
                a.refresh()
            });
            SetTimer(hwnd, 1, 5000, None);
            0
        }
        WM_TIMER if wp == 2 => {
            actions::verify(hwnd);
            0
        }
        WM_DESTROY => {
            APP.with(|cell| {
                let mut a = cell.borrow_mut();
                if a.game.active() {
                    a.game.restore()
                }
            });
            PostQuitMessage(0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => {
            let m = &mut *(lp as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd).max(96);
            m.ptMinTrackSize = POINT {
                x: (850 * dpi / 96) as i32,
                y: (535 * dpi / 96) as i32,
            };
            0
        }
        WM_PAINT | WM_TIMER | WM_KEYDOWN | WM_CHAR | WM_MOUSEWHEEL | WM_LBUTTONDOWN => {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            if msg == WM_TIMER && IsIconic(hwnd) != 0 {
                return 0;
            }
            if matches!(msg, WM_LBUTTONDOWN | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR) {
                let (handled, plan) = APP.with(|cell| {
                    let mut a = cell.borrow_mut();
                    let was = a.home.advanced;
                    let (width, height) = (
                        (r.right as f64 / a.scale) as i32,
                        (r.bottom as f64 / a.scale) as i32,
                    );
                    let p = a.navigate(msg, wp, lp, width, height);
                    (!was || !a.home.advanced || p.is_some(), p)
                });
                if handled {
                    if APP.with(|cell| std::mem::take(&mut cell.borrow_mut().startup.settings)) {
                        home::startup::show_settings(hwnd)
                    }
                    let review = APP.with(|cell| {
                        let mut a = cell.borrow_mut();
                        std::mem::take(&mut a.game.pending).then(|| a.game.confirmation())
                    });
                    if let Some(summary) = review {
                        KillTimer(hwnd, 1);
                        if actions::confirm_game(hwnd, &summary) {
                            APP.with(|cell| {
                                let mut a = cell.borrow_mut();
                                a.prefs = insights::Preferences::load();
                                a.refresh();
                                let App {
                                    game, scan, failed, ..
                                } = &mut *a;
                                game.apply(scan, *failed);
                            });
                        }
                        SetTimer(hwnd, 1, 5000, None);
                    }

                    if let Some(plan) = plan {
                        KillTimer(hwnd, 1);
                        actions::simple_close(hwnd, plan);
                        APP.with(|cell| {
                            let mut a = cell.borrow_mut();
                            a.refresh();
                        });
                        SetTimer(hwnd, 1, 5000, None);
                    }
                    InvalidateRect(hwnd, null_mut(), 0);
                    return 0;
                }
            }
            // Menus and dialogs pump messages. Release all RefCell borrows first.
            let clicked = msg == WM_LBUTTONDOWN
                && APP.with(|cell| {
                    let scale = cell.borrow().scale;
                    let edge = (r.right - (lp & 65535) as i32) as f64 / scale;
                    let bottom = (r.bottom - (lp >> 16) as i32) as f64 / scale;
                    (203.0..=347.0).contains(&edge) && (3.0..=33.0).contains(&bottom)
                });
            if clicked || (msg == WM_KEYDOWN && wp == 120 && lp & (1 << 30) == 0) {
                let plan = APP.with(|cell| {
                    let a = cell.borrow();
                    if a.failed {
                        return None;
                    }
                    let i = a.pos()?;
                    actions::Plan::from_group(&a.scan.groups[a.order[i]])
                });
                KillTimer(hwnd, 1);
                actions::menu(hwnd, plan);
                APP.with(|cell| {
                    let mut a = cell.borrow_mut();
                    if !a.paused {
                        a.refresh()
                    }
                });
                SetTimer(hwnd, 1, 5000, None);
                InvalidateRect(hwnd, null_mut(), 0);
                return 0;
            }
            APP.with(|app| {
                let mut a = app.borrow_mut();
                let w = (r.right as f64 / a.scale) as i32;
                let h = (r.bottom as f64 / a.scale) as i32;
                let rows = ((h - TOP - FOOT) / ROW).max(1) as usize;
                if msg == WM_PAINT {
                    let mut ps: PAINTSTRUCT = zeroed();
                    let out = BeginPaint(hwnd, &mut ps);
                    let dc = CreateCompatibleDC(out);
                    let bitmap = CreateCompatibleBitmap(out, r.right, r.bottom);
                    let old = SelectObject(dc, bitmap);
                    a.paint(dc, w, h, rows);
                    BitBlt(out, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
                    SelectObject(dc, old);
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                    EndPaint(hwnd, &ps);
                } else {
                    if msg == WM_TIMER {
                        if a.paused {
                            return;
                        }
                        a.refresh()
                    } else {
                        a.input(msg, wp, lp, w, h, rows)
                    }
                    InvalidateRect(hwnd, null_mut(), 0);
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let h = GetModuleHandleW(null_mut());
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            hInstance: h,
            lpfnWndProc: Some(window),
            lpszClassName: w!("FeatherMonitor"),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        if RegisterClassW(&class) == 0 {
            return;
        }
        let dpi = GetDpiForSystem() as i32;
        let hwnd = CreateWindowExW(
            0,
            class.lpszClassName,
            w!("Feather 0.8.1   /   Process monitor"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            (980 * dpi / 96).min(GetSystemMetrics(SM_CXSCREEN)),
            (720 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN) - 50),
            null_mut(),
            null_mut(),
            h,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_and_cycle_evidence() {
        let mut a = App::default();
        a.scan.groups.push(Group {
            name: "Quiet".into(),
            ..Default::default()
        });
        a.scan.groups.push(Group {
            name: "Busy".into(),
            findings: vec![
                watch::Finding {
                    title: "High turnover",
                    detail: "rotation".into(),
                },
                watch::Finding {
                    title: "RAM growth",
                    detail: "growth".into(),
                },
            ],
            ..Default::default()
        });
        a.input(WM_KEYDOWN, 117, 0, 900, 620, 8);
        assert_eq!(a.order, vec![1]);
        assert_eq!(a.pos(), Some(0));
        a.input(WM_KEYDOWN, 118, 0, 900, 620, 8);
        assert_eq!(a.reason, 1);
        a.query = "turnover".into();
        a.sort_rows();
        assert_eq!(a.order, vec![1]);
        a.scan.groups[1].findings.clear();
        a.sort_rows();
        assert!(a.order.is_empty());
        assert_eq!(a.pos(), None);
        a.input(WM_CHAR, 27, 0, 900, 620, 8);
        a.input(WM_KEYDOWN, 117, 0, 900, 620, 8);
        assert_eq!(a.order.len(), 2);
    }
}
