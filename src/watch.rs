//! Evidence from consecutive snapshots only. No process controls or persistent logs.
use crate::scan::Group;
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

const MIB: u64 = 1 << 20;
#[derive(Default)]
pub struct Watch {
    last: Option<Instant>,
    active: HashMap<(String, String), History>,
}
#[derive(Default)]
struct History {
    cpu: f64,
    quiet: f64,
    io: f64,
    detached: f64,
    was_detached: bool,
    samples: VecDeque<Sample>,
    // Track only currently visible helpers whose original launcher was seen.
    launchers: HashMap<(u32, u64), (String, Option<Instant>)>,
}
struct Sample {
    at: Instant,
    count: usize,
    ram: u64,
    starts: usize,
    ends: usize,
}
pub struct Finding {
    pub title: &'static str,
    pub detail: String,
}

impl Watch {
    pub fn observe(&mut self, groups: &mut [Group], births: &HashMap<u32, u64>, now: Instant) {
        let dt = self
            .last
            .replace(now)
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f64());
        // No interpolation across sleeps, minimization or stalled scans.
        let mut previous = std::mem::take(&mut self.active);
        if dt > 12.0 {
            previous.clear()
        }
        let names: HashMap<u32, String> = groups
            .iter()
            .flat_map(|g| g.ids.iter().map(|&(pid, _)| (pid, g.name.clone())))
            .collect();
        for g in groups {
            let key = (g.name.clone(), g.path.clone());
            let mut h = previous.remove(&key).unwrap_or_default();
            h.update(g, births, now, dt);
            if matches!(g.kind, "Helper" | "Runtime") || g.name == "Gradle daemon" {
                let mut before = std::mem::take(&mut h.launchers);
                let mut example = None;
                for (&(pid, parent), &born) in g.ids.iter().zip(&g.born) {
                    if born == 0 || parent == 0 {
                        continue;
                    }
                    let key = (pid, born);
                    if let Some(name) = names.get(&parent).filter(|n| {
                        **n != g.name && births.get(&parent).is_some_and(|&t| t != 0 && t <= born)
                    }) {
                        h.launchers.insert(key, (name.clone(), None));
                    } else if let Some((name, missing)) = before.remove(&key) {
                        if births.get(&parent).is_some_and(|&t| t <= born) {
                            continue;
                        }
                        let since = missing.unwrap_or(now);
                        if now.duration_since(since).as_secs() >= 30 {
                            example = Some(name.clone())
                        }
                        h.launchers.insert(key, (name, Some(since)));
                    }
                }
                if let Some(name) = example {
                    g.findings.push(Finding{title:"Helper still running",detail:format!("A helper is still running 30s after its launcher ({name}) disappeared. This can be normal.")});
                }
            }
            self.active.insert(key, h);
        }
    }
}
fn streak(value: &mut f64, high: bool, dt: f64) -> bool {
    *value = if high { *value + dt } else { 0. };
    *value >= 30.
}
impl History {
    fn update(&mut self, g: &mut Group, births: &HashMap<u32, u64>, now: Instant, dt: f64) {
        let n = g.ids.len();
        let ram = g.ram.unwrap_or_default();
        let detached = g
            .ids
            .iter()
            .filter(|(pid, parent)| {
                if *parent == 0 {
                    return false;
                }
                let Some(&born) = births.get(pid) else {
                    return false;
                };
                born != 0 && births.get(parent).is_none_or(|&p| p > born)
            })
            .count();
        g.detached = detached;
        g.findings.clear();
        let mut flag = |title, detail| g.findings.push(Finding { title, detail });
        if g.name == "Gradle daemon" && n >= 8 {
            flag(
                "Gradle cluster",
                format!(
                    "{n} Gradle workers in one group (threshold 8). Check for parallel builds."
                ),
            );
        }
        let delta = if self.samples.is_empty() { 0. } else { dt };
        if g.starts == 0 && g.cpu.is_some_and(|v| v < 0.1) && g.io.is_some_and(|v| v < 16384.) {
            self.quiet += delta
        } else {
            self.quiet = 0.
        }
        g.quiet = self.quiet;
        let working = matches!(g.kind, "Runtime" | "Helper") || g.name == "Gradle daemon";
        let missing = working && detached >= 3 && detached * 2 >= n;
        let ongoing = self.was_detached && missing;
        self.was_detached = missing;
        if streak(&mut self.detached, ongoing, delta) {
            flag("Missing parents",format!("{detached} of {n} lack a live original parent. Group above threshold for {:.0}s.",self.detached));
        }
        if streak(&mut self.cpu, g.cpu.unwrap_or_default() >= 10., delta) {
            flag(
                "Sustained CPU",
                format!(
                    "CPU at least 10% for {:.0}s. Current sample {:.1}%.",
                    self.cpu,
                    g.cpu.unwrap()
                ),
            );
        }
        if streak(
            &mut self.io,
            g.io.unwrap_or_default() >= 25. * MIB as f64,
            delta,
        ) {
            flag(
                "Sustained I/O",
                format!(
                    "I/O at least 25 MiB/s for {:.0}s. Includes network and device traffic.",
                    self.io
                ),
            );
        }

        // A new PID or a reused PID with a different creation time counts as a start.
        let (starts, ends) = self.samples.back().map_or((0, 0), |p| {
            (g.starts, p.count.saturating_sub(n.saturating_sub(g.starts)))
        });
        self.samples.push_back(Sample {
            at: now,
            count: n,
            ram,
            starts,
            ends,
        });
        while self.samples.len() > 64
            || self
                .samples
                .get(1)
                .is_some_and(|p| now.duration_since(p.at) >= Duration::from_secs(60))
        {
            self.samples.pop_front();
        }
        let base = &self.samples[0];
        let age = now.duration_since(base.at).as_secs_f64();
        let mut added = 0;
        let mut lost = 0;
        let mut low = n;
        for p in self
            .samples
            .iter()
            .rev()
            .take_while(|p| now.duration_since(p.at) <= Duration::from_secs(30))
        {
            added += p.starts;
            lost += p.ends;
            low = low.min(p.count);
        }
        if n >= low + 10 && n >= low * 2 {
            flag(
                "Rapid growth",
                format!(
                    "Group grew from {low} to {n} processes within 30s. Check recent launches."
                ),
            );
        }
        if added >= 6 && lost >= 6 {
            flag("High turnover",format!("{added} arrivals and {lost} departures within 30s. Normal worker rotation is possible."));
        }
        let growth = ram.saturating_sub(base.ram);
        if age >= 60. && n == base.count && growth >= 256 * MIB && growth >= base.ram / 4 {
            flag("RAM growth",format!("Working set grew by {} MiB over {age:.0}s at equal start and end counts. Check workload.",growth/MIB));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Group {
        Group {
            name: "Example".into(),
            kind: "Runtime",
            ids: vec![(4, 1), (5, 2), (6, 3)],
            ram: Some(100 * MIB),
            ..Default::default()
        }
    }
    fn observe(w: &mut Watch, g: &mut Group, t: Instant) {
        w.observe(
            std::slice::from_mut(g),
            &HashMap::from([(4, 100), (5, 100), (6, 100), (1, 101)]),
            t,
        );
    }
    fn has(g: &Group, title: &str) -> bool {
        g.findings.iter().any(|x| x.title == title)
    }
    #[test]
    fn sustained_load_and_reused_parent() {
        let mut w = Watch::default();
        let mut g = sample();
        let now = Instant::now();
        g.cpu = Some(10.);
        g.io = Some(25. * MIB as f64);
        for i in 0..6 {
            observe(&mut w, &mut g, now + Duration::from_secs(i * 5));
            assert!(!g.review())
        }
        observe(&mut w, &mut g, now + Duration::from_secs(30));
        assert_eq!(g.detached, 3);
        assert!(has(&g, "Missing parents") && has(&g, "Sustained CPU") && has(&g, "Sustained I/O"));
        observe(&mut w, &mut g, now + Duration::from_secs(60));
        assert!(!g.review());
    }
    #[test]
    fn tracks_only_observed_launches() {
        let mut watch = Watch::default();
        let now = Instant::now();
        let mut groups = vec![
            Group {
                name: "Host".into(),
                ids: vec![(1, 0)],
                born: vec![10],
                ..Default::default()
            },
            Group {
                name: "Worker".into(),
                kind: "Helper",
                ids: vec![(2, 1)],
                born: vec![20],
                ..Default::default()
            },
        ];
        watch.observe(&mut groups, &HashMap::from([(1, 10), (2, 20)]), now);
        groups.remove(0);
        for t in 1..=7 {
            watch.observe(
                &mut groups,
                &HashMap::from([(2, 20)]),
                now + Duration::from_secs(t * 5),
            );
            assert_eq!(has(&groups[0], "Helper still running"), t == 7);
        }
        groups[0].born[0] = 60;
        watch.observe(
            &mut groups,
            &HashMap::from([(2, 60)]),
            now + Duration::from_secs(40),
        );
        assert!(!groups[0].review());
    }
    #[test]
    fn typical_browser_and_spike() {
        let mut w = Watch::default();
        let mut g = sample();
        let now = Instant::now();
        g.kind = "Browser";
        g.ids.resize(80, (4, 1));
        for i in 0..14 {
            g.cpu = Some(if i == 3 { 90. } else { 2. });
            observe(&mut w, &mut g, now + Duration::from_secs(i * 5));
            assert!(!g.review())
        }
    }
    #[test]
    fn growth_and_expiry() {
        let mut w = Watch::default();
        let mut g = sample();
        let now = Instant::now();
        g.kind = "Browser";
        observe(&mut w, &mut g, now);
        g.ids.resize(15, (4, 1));
        g.starts = 12;
        observe(&mut w, &mut g, now + Duration::from_secs(5));
        assert!(has(&g, "Rapid growth"));
        g.starts = 6;
        observe(&mut w, &mut g, now + Duration::from_secs(10));
        assert!(has(&g, "High turnover"));
        g.starts = 0;
        for i in 3..=13 {
            g.ram = Some(400 * MIB);
            observe(&mut w, &mut g, now + Duration::from_secs(i * 5))
        }
        assert_eq!(g.findings.len(), 1);
        assert!(has(&g, "RAM growth"));
        observe(&mut w, &mut g, now + Duration::from_secs(75));
        assert!(!g.review());
    }
}
