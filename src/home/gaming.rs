use super::*;
use actions::Plan;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Default)]
enum Choice {
    #[default]
    Keep,
    Lower,
    Close,
}
struct Item {
    key: String,
    name: String,
    path: String,
    plan: Plan,
    bytes: u64,
    excluded: bool,
    worker: bool,
    choice: Choice,
}
#[derive(Default)]
pub(crate) struct Gaming {
    pub open: bool,
    items: Vec<Item>,
    offset: usize,
    undo: Vec<Plan>,
    message: String,
    pub pending: bool,
}
const START: i32 = 167;
const ROW_H: i32 = 62;
fn capacity(h: i32) -> usize {
    ((h - START - 159) / ROW_H).max(1) as usize
}

// Be conservative with ambiguous names. A shared shell is not itself a candidate.
fn protected(groups: &[Group]) -> HashSet<String> {
    let mut blocked: HashSet<_> = groups
        .iter()
        .filter(|g| {
            g.keep || g.skip_game || matches!(g.kind, "Gaming" | "Chat" | "Graphics" | "Security")
        })
        .map(|g| g.name.clone())
        .collect();
    loop {
        let n = blocked.len();
        for g in groups {
            if g.children.iter().any(|name| blocked.contains(name)) {
                blocked.insert(g.name.clone());
            }
        }
        if blocked.len() == n {
            break;
        }
    }
    // Walk down only from launchers, never from their ancestors (often Explorer).
    let mut family: HashSet<_> = groups
        .iter()
        .filter(|g| g.kind == "Gaming")
        .map(|g| g.name.clone())
        .collect();
    loop {
        let n = family.len();
        for g in groups {
            if family.contains(&g.name) {
                family.extend(g.children.iter().cloned());
            }
        }
        if n == family.len() {
            break;
        }
    }
    blocked.extend(family);
    blocked
}
fn candidates(groups: &[Group]) -> Vec<Item> {
    let blocked = protected(groups);
    let mut items: Vec<_> = groups
        .iter()
        .filter_map(|g| {
            if matches!(
                g.kind,
                "Gaming" | "Chat" | "Graphics" | "Security" | "Unclassified"
            ) || g.keep
                || (blocked.contains(&g.name) && !g.skip_game)
            {
                return None;
            }
            Some(Item {
                key: insights::preference_key(g)?,
                name: title(g).to_string(),
                path: g.path.clone(),
                plan: Plan::from_group(g)?,
                bytes: g.private,
                excluded: g.skip_game,
                worker: g.name == "Gradle daemon",
                choice: Choice::Keep,
            })
        })
        .collect();
    items.sort_by_key(|r| std::cmp::Reverse(r.bytes));
    items
}
impl Gaming {
    pub fn active(&self) -> bool {
        !self.undo.is_empty()
    }
    fn reset(&mut self, scan: &Scan, failed: bool) {
        self.open = true;
        self.offset = 0;
        self.items = if failed {
            vec![]
        } else {
            candidates(&scan.groups)
        };
        self.message = if failed {
            "Scan failed. Refresh before choosing apps.".into()
        } else {
            String::new()
        };
    }
    fn totals(&self) -> (usize, usize, u64) {
        let (mut lower, mut close, mut bytes) = (0, 0, 0);
        for item in self.items.iter().filter(|i| !i.excluded) {
            match item.choice {
                Choice::Keep => {}
                Choice::Lower => lower += 1,
                Choice::Close => {
                    close += 1;
                    bytes += item.bytes
                }
            }
        }
        (lower, close, bytes)
    }
    pub fn confirmation(&self) -> String {
        let mut text = String::from("Apply these choices to the listed app groups?\n\n");
        for item in self
            .items
            .iter()
            .filter(|i| !i.excluded && i.choice != Choice::Keep)
        {
            let verb = if item.choice == Choice::Lower {
                "Lower priority"
            } else {
                "Ask all windows to close"
            };
            text.push_str(&format!(
                "{verb} — {} ({} processes)\n{}\n\n",
                item.name,
                item.plan.count(),
                item.path
            ));
        }
        text.push_str("Save work before closing apps. Background tasks may remain. Feather can restore priority while it is running. Closed apps will not reopen.\n\nContinue?");
        text
    }
    pub fn apply(&mut self, scan: &Scan, failed: bool) {
        if failed {
            self.message = "Couldn’t verify the apps. Nothing changed.".into();
            return;
        }
        let live = candidates(&scan.groups);
        let (mut lowered, mut requests, mut skipped) = (0, 0, 0);
        for item in self
            .items
            .iter_mut()
            .filter(|i| !i.excluded && i.choice != Choice::Keep)
        {
            let choice = std::mem::take(&mut item.choice);
            let Some(p) = live
                .iter()
                .filter(|r| !r.excluded && r.key == item.key)
                .find_map(|r| item.plan.subset(&r.plan))
            else {
                skipped += item.plan.count();
                continue;
            };
            let done = match choice {
                Choice::Lower => {
                    let changed = p.lower_for_game();
                    let n = changed.count();
                    if n > 0 {
                        self.undo.push(changed)
                    }
                    lowered += n;
                    n
                }
                Choice::Close => {
                    let n = p.close_for_game();
                    requests += n;
                    n
                }
                Choice::Keep => 0,
            };
            skipped += item.plan.count() - done;
        }
        self.message=format!("Processes   •   {lowered} lowered     {requests} sent close requests     {skipped} skipped. Check for save prompts.");
        self.items = candidates(&scan.groups);
        self.offset = 0;
    }
    pub fn restore(&mut self) {
        let total: usize = self.undo.iter().map(Plan::count).sum();
        let restored: usize = self.undo.drain(..).map(|p| p.restore_game()).sum();
        self.message=format!("Restored {restored} of {total} priorities. Exited, changed or inaccessible processes are skipped.");
    }
}
impl App {
    pub(super) fn open_game(&mut self) {
        self.home.activity = 1;
        self.game.reset(&self.scan, self.failed);
    }
    pub(super) fn game_input(&mut self, msg: u32, key: usize, x: i32, y: i32, w: i32, h: i32) {
        let click = msg == WM_LBUTTONDOWN;
        if (msg == WM_KEYDOWN && key == 27) || (click && y < 61 && x < 179) {
            self.game.open = false;
            return;
        }
        if (click && y < 61 && x >= w - 158) || (msg == WM_KEYDOWN && key == 116) {
            self.prefs = insights::Preferences::load();
            self.refresh();
            self.open_game();
            return;
        }
        let size = capacity(h);
        let game = &mut self.game;
        if click && (h - 70..h - 23).contains(&y) {
            if (24..226).contains(&x) {
                for r in &mut game.items {
                    if !r.excluded {
                        r.choice = Choice::Lower
                    }
                }
                game.message.clear()
            } else if (235..353).contains(&x) {
                for r in &mut game.items {
                    r.choice = Choice::Keep
                }
                game.message.clear()
            } else if (w - 455..w - 241).contains(&x) && game.active() {
                game.restore()
            } else if x >= w - 226 && x < w - 24 && !self.failed {
                let (l, c, _) = game.totals();
                game.pending = l + c > 0
            }
            return;
        }
        if click && y >= START && y < START + size as i32 * ROW_H {
            if let Some(r) = game
                .items
                .get_mut(game.offset + ((y - START) / ROW_H) as usize)
            {
                let left = w - 433;
                if (w - 139..w - 24).contains(&x) {
                    if self.prefs.toggle(r.key.clone(), 4).is_err() {
                        game.message = "Couldn’t save the exclusion. No change made.".into();
                        return;
                    }
                    for g in &mut self.scan.groups {
                        self.prefs.assign(g)
                    }
                    r.excluded = !r.excluded;
                    r.choice = Choice::Keep;
                    game.message = if r.excluded {
                        "Excluded from future gaming sessions. Select Include to undo.".into()
                    } else {
                        "Included again. Choose an action to change this app.".into()
                    };
                } else if !r.excluded {
                    if (left..left + 77).contains(&x) {
                        r.choice = Choice::Keep
                    }
                    if (left + 82..left + 183).contains(&x) {
                        r.choice = Choice::Lower
                    }
                    if !r.worker && (left + 188..left + 281).contains(&x) {
                        r.choice = Choice::Close
                    }
                    game.message.clear();
                }
            }
        }
        let delta = if msg == WM_MOUSEWHEEL {
            -((key >> 16) as i16 as isize).signum()
        } else if (click && (116..157).contains(&y) && x >= w - 113)
            || (msg == WM_KEYDOWN && key == 34)
        {
            size as isize
        } else if (click && (116..157).contains(&y) && x >= w - 213)
            || (msg == WM_KEYDOWN && key == 33)
        {
            -(size as isize)
        } else {
            0
        };
        game.offset = game
            .offset
            .saturating_add_signed(delta)
            .min(game.items.len().saturating_sub(size));
    }
    pub(super) fn paint_game(
        &mut self,
        w: i32,
        h: i32,
        fill: impl Fn(i32, i32, i32, i32, u32),
        draw: impl Fn(i32, i32, i32, i32, &str, u32, usize),
    ) {
        let game = &mut self.game;
        let button = |x, y, r, b, label: &str, color| {
            fill(x, y, r, b, color);
            draw(
                x + 12,
                y,
                r - 3,
                b - y,
                label,
                if color == SOFT { TEXT } else { INK },
                1,
            );
        };
        draw(24, 9, 176, 51, "‹   Home", MINT, 1);
        draw(177, 9, w - 164, 51, "Gaming Mode", TEXT, 2);
        button(w - 158, 14, w - 24, 55, "Refresh list", SOFT);
        draw(24,61,w-20,28,"Lower gives other apps less CPU priority. Close asks all windows to quit. Exclude saves a gaming exception.",TEXT,0);
        draw(
            24,
            87,
            w - 20,
            25,
            "Known launchers, chat and system tools stay untouched. Keep any app your game needs.",
            MUTED,
            0,
        );
        let size = capacity(h);
        game.offset = game.offset.min(game.items.len().saturating_sub(size));
        let end = (game.offset + size).min(game.items.len());
        draw(
            24,
            115,
            w - 216,
            43,
            &format!(
                "Preview   •   {}–{} of {} groups     /     Refresh to reset choices",
                if end == 0 { 0 } else { game.offset + 1 },
                end,
                game.items.len()
            ),
            MINT,
            1,
        );
        if game.offset > 0 {
            button(w - 213, 117, w - 118, 154, "‹  Prev", SOFT)
        }
        if end < game.items.len() {
            button(w - 113, 117, w - 24, 154, "Next  ›", SOFT)
        }
        if end == 0 {
            draw(
                28,
                START,
                w - 28,
                50,
                "No eligible apps in this snapshot. You can keep playing.",
                MUTED,
                0,
            )
        }
        for (n, r) in game.items.iter().skip(game.offset).take(size).enumerate() {
            let y = START + n as i32 * ROW_H;
            let x = w - 433;
            fill(24, y, w - 24, y + 56, PANEL);
            draw(
                37,
                y + 2,
                x - 10,
                27,
                &format!("{}     •     {}", r.name, memory(r.bytes)),
                TEXT,
                1,
            );
            draw(37, y + 27, x - 9, 25, &r.path, MUTED, 3);
            if r.excluded {
                draw(
                    x + 12,
                    y,
                    w - 145,
                    56,
                    "Excluded from Gaming Mode",
                    MUTED,
                    1,
                )
            } else {
                button(
                    x,
                    y + 9,
                    x + 77,
                    y + 47,
                    "Keep",
                    if r.choice == Choice::Keep { MINT } else { SOFT },
                );
                button(
                    x + 82,
                    y + 9,
                    x + 183,
                    y + 47,
                    "Lower",
                    if r.choice == Choice::Lower {
                        BLUE
                    } else {
                        SOFT
                    },
                );
                if !r.worker {
                    button(
                        x + 188,
                        y + 9,
                        x + 281,
                        y + 47,
                        "Close",
                        if r.choice == Choice::Close {
                            AMBER
                        } else {
                            SOFT
                        },
                    )
                }
            }
            button(
                w - 139,
                y + 9,
                w - 30,
                y + 47,
                if r.excluded { "Include" } else { "Exclude" },
                SOFT,
            );
        }
        let (l, c, b) = game.totals();
        draw(24,h-155,w-24,34,&format!("{l} to lower     •     {c} to close     •     Estimated {} freed if all apps marked Close exit",memory(b)),TEXT,1);
        draw(
            24,
            h - 119,
            w - 24,
            38,
            if !game.message.is_empty() {
                &game.message
            } else if game.active() {
                "Feather will try to restore changed priorities on exit. Closed apps stay closed."
            } else {
                "Review the list before applying. Lowering priority does not free memory."
            },
            if game.message.is_empty() {
                MUTED
            } else {
                AMBER
            },
            0,
        );
        button(24, h - 70, 226, h - 23, "Select Lower for all", SOFT);
        button(235, h - 70, 353, h - 23, "Clear", SOFT);
        if game.active() {
            button(w - 455, h - 70, w - 241, h - 23, "Restore priorities", BLUE)
        }
        button(
            w - 226,
            h - 70,
            w - 24,
            h - 23,
            if self.failed {
                "Refresh required"
            } else if l + c == 0 {
                "Choose apps first"
            } else {
                "Review & apply…"
            },
            if l + c > 0 && !self.failed {
                MINT
            } else {
                SOFT
            },
        );
    }
}
#[cfg(test)]
pub(crate) fn fixture_roundtrip(g: &Group) {
    let mut game = Gaming::default();
    let mut scan = Scan::default();
    scan.groups.push(Group {
        name: "Test helper".into(),
        kind: "Editor",
        path: g.path.clone(),
        ids: g.ids.clone(),
        born: g.born.clone(),
        ..Default::default()
    });
    game.reset(&scan, false);
    assert_eq!(game.items.len(), 1);
    game.items[0].choice = Choice::Lower;
    game.apply(&scan, false);
    assert_eq!(game.undo[0].count(), 3);
    game.restore();
    assert!(!game.active());
    assert!(game.message.contains("Restored 3 of 3"));
}
#[cfg(test)]
mod tests {
    use super::*;
    fn example(name: &str, file: &str, kind: &'static str) -> Group {
        Group {
            name: name.into(),
            path: format!(r"C:\Demo\{file}.exe"),
            kind,
            private: 512,
            ids: vec![(999, 100)],
            born: vec![500],
            ..Default::default()
        }
    }
    #[test]
    fn protected_launch_chain() {
        let mut g = vec![
            example("Steam", "steam", "Gaming"),
            example("Voice", "discord", "Chat"),
            example("Browser", "chrome", "Browser"),
            example("Code", "code", "Development"),
            example("Music", "spotify", "Media"),
            example("Other", "unknown", "Unclassified"),
        ];
        g[0].children.push("Other".into());
        g[5].children.push("Browser".into());
        g[3].children.push("Steam".into());
        let items = candidates(&g);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Music");
        g[4].keep = true;
        assert!(candidates(&g).is_empty());
    }
    #[test]
    fn preview_never_executes_and_skips_exclusions() {
        let mut a = App {
            scale: 1.,
            ..Default::default()
        };
        let mut skip = example("Not now", "spotify", "Media");
        skip.skip_game = true;
        a.scan.groups = vec![
            example("Brave", "brave", "Browser"),
            skip,
            example("Gradle daemon", "java", "Development"),
        ];
        a.open_game();
        assert!(a.game.open);
        assert_eq!(a.game.totals(), (0, 0, 0));
        a.game_input(WM_LBUTTONDOWN, 0, 88, 637, 960, 680);
        assert_eq!(a.game.totals(), (2, 0, 0));
        assert!(!a.game.confirmation().contains("Not now"));
        a.game_input(WM_LBUTTONDOWN, 0, 740, 191, 960, 680);
        a.game_input(WM_LBUTTONDOWN, 0, 740, 315, 960, 680);
        assert_eq!(a.game.totals(), (1, 1, 512));
        assert!(a.game.confirmation().contains("Ask all windows to close"));
        a.game_input(WM_LBUTTONDOWN, 0, 811, 625, 960, 680);
        assert!(a.game.pending);
        assert!(!a.game.active());
        a.game.apply(&a.scan, true);
        assert!(!a.game.active());
    }
    #[test]
    fn changed_snapshot_skips_stale_target() {
        let mut a = App::default();
        a.scan.groups.push(example("Brave", "brave", "Browser"));
        a.open_game();
        a.game.items[0].choice = Choice::Lower;
        a.scan.groups[0].born[0] += 1;
        a.game.apply(&a.scan, false);
        assert!(a.game.message.contains("1 skipped"));
        assert!(!a.game.active());
    }
}
