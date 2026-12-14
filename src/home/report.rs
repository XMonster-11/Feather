use super::*;

fn top(s: &Scan, metric: usize) -> Option<&Group> {
    let value = |g: &Group| match metric {
        0 => g.cpu.unwrap_or_default(),
        1 => g.private as f64,
        _ => g.io.unwrap_or_default(),
    };
    s.groups
        .iter()
        .filter(|g| value(g) > 0.)
        .max_by(|a, b| value(a).total_cmp(&value(b)))
}
fn summary(s: &Scan) -> &'static str {
    if s.busy.is_none() || s.total == 0 {
        "Collecting the first readings…"
    } else if s.busy.unwrap() >= 80. && s.used as f64 / s.total as f64 >= 0.9 {
        "Processor and memory use are both high"
    } else if s.busy.unwrap() >= 80. {
        "Your processor is busy right now"
    } else if s.used as f64 / s.total as f64 >= 0.9 {
        "Your computer has little memory available"
    } else if s.groups.iter().any(|g| g.review() && !g.muted) {
        "Some apps are worth checking"
    } else {
        "No clear processor or memory pressure right now"
    }
}
impl App {
    pub(super) fn report_input(&mut self, click: bool, x: i32, y: i32, key: usize) {
        if key == 27 {
            self.home.report = false;
            return;
        }
        if click && x >= 24 && (191..416).contains(&y) && !self.failed {
            let i = ((y - 191) / 75) as usize;
            if let Some(g) = top(&self.scan, i) {
                self.home.detail = Some((g.name.clone(), g.path.clone()));
                self.home.reason = 0;
                self.home.about = false;
            }
        }
    }
    pub(super) fn paint_report(
        &self,
        w: i32,
        h: i32,
        fill: &impl Fn(i32, i32, i32, i32, u32),
        draw: &impl Fn(i32, i32, i32, i32, &str, u32, usize),
    ) {
        let s = &self.scan;
        draw(24, 69, w - 24, 43, "Performance report", MINT, 1);
        if self.failed {
            draw(
                24,
                120,
                w - 24,
                40,
                "No fresh readings. Press F5 to try again.",
                AMBER,
                4,
            );
            return;
        }
        draw(24, 112, w - 24, 40, summary(s), TEXT, 2);
        draw(
            24,
            151,
            w - 24,
            32,
            "Largest contributors in this sample. Select a row for advice before closing anything.",
            MUTED,
            0,
        );
        for (i, heading) in ["Processor", "Private memory", "Data transfer"]
            .iter()
            .enumerate()
        {
            let y = 191 + i as i32 * 75;
            fill(24, y, w - 24, y + 68, PANEL);
            draw(42, y, w / 4, 34, heading, MINT, 1);
            if let Some(g) = top(s, i) {
                let value = match i {
                    0 => pct(g.cpu),
                    1 => memory(g.private),
                    _ => format!("{:.2} MiB/s", g.io.unwrap_or_default() / 1048576.),
                };
                draw(w / 4, y, w - 192, 34, title(g), TEXT, 4);
                draw(w - 186, y, w - 48, 34, &value, TEXT, 1);
                draw(w - 47, y, w - 25, 34, "›", MINT, 4);
            } else {
                draw(w / 4, y, w - 40, 34, "No measurable activity yet", MUTED, 1)
            }
            let note=match i{
0=>format!("Total processor use is {}. Check whether this app stays busy after your task ends.",pct(s.busy)),
1=>format!("{} available. Apps can use memory without slowing down your computer.",memory(s.total.saturating_sub(s.used))),
_=>"Includes network and device traffic. A high rate alone doesn’t tell us the disk is slow.".into()
};
            draw(42, y + 32, w - 37, 30, &note, MUTED, 0);
        }
        draw(24,416,w-24,29,"These readings can’t diagnose every slowdown. The graphics card and temperature aren’t measured.",MUTED,0);
        if h >= 530 {
            let optional: Vec<_> = s
                .groups
                .iter()
                .filter(|g| can_close(g, self.home.activity))
                .collect();
            let bytes: u64 = optional.iter().map(|g| g.private).sum();
            draw(
                24,
                456,
                w - 24,
                34,
                &format!(
                    "{} optional app groups use {} of private memory",
                    optional.len(),
                    memory(bytes)
                ),
                TEXT,
                4,
            );
            draw(24,491,w-24,28,"This is a rough estimate of what a full exit could release. Closing windows may leave helpers running.",MUTED,0);
        }
        if h >= 608 {
            draw(24, 539, w - 24, 32, "What to try first", MINT, 4);
            let tip = if s.busy.unwrap_or_default() >= 80. {
                "Let active work finish before closing anything. Compare the processor reading again in 30 seconds."
            } else if s.total > 0 && s.used as f64 / s.total as f64 >= 0.9 {
                "Save your work and close an unused app. Check whether available memory increases."
            } else {
                "Check this page while the slowdown is happening. Watch for repeated alerts on Home."
            };
            draw(24, 570, w - 24, 30, tip, TEXT, 0);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_measurements_without_guessing() {
        let mut s = Scan::default();
        assert!(summary(&s).contains("Collecting"));
        assert!(top(&s, 2).is_none());
        s.total = 100;
        s.used = 92;
        s.busy = Some(14.);
        s.groups = vec![
            Group {
                cpu: Some(6.),
                private: 40,
                ..Default::default()
            },
            Group {
                cpu: Some(8.),
                private: 10,
                ..Default::default()
            },
        ];
        assert_eq!(top(&s, 0).unwrap().cpu, Some(8.));
        assert_eq!(top(&s, 1).unwrap().private, 40);
        assert!(summary(&s).contains("little memory"));
        s.busy = Some(87.);
        assert!(summary(&s).contains("both high"));
    }
}
