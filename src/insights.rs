use crate::scan::Group;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows_sys::Win32::Storage::FileSystem::*;

type Entry = (&'static str, &'static str, &'static str);
pub fn catalogue() -> &'static HashMap<&'static str, Entry> {
    static TABLE: OnceLock<HashMap<&str, Entry>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("../knowledge/apps.tsv")
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .filter_map(|line| {
                let mut fields = line.split('|');
                Some((
                    fields.next()?,
                    (fields.next()?, fields.next()?, fields.next()?),
                ))
            })
            .collect()
    })
}

// Map live parent-child links across groups. Timestamps reject recycled parent IDs.
pub fn link(groups: &mut [Group]) {
    let mut live = HashMap::new();
    for (i, g) in groups.iter().enumerate() {
        for (&(id, _), &born) in g.ids.iter().zip(&g.born) {
            live.insert(id, (i, born));
        }
    }
    let mut pairs = BTreeSet::new();
    for (i, g) in groups.iter().enumerate() {
        for (&(_, pid), &born) in g.ids.iter().zip(&g.born) {
            if let Some(&(parent, start)) = live.get(&pid) {
                if parent != i && start != 0 && start <= born {
                    pairs.insert((parent, i));
                }
            }
        }
    }
    for (parent, child) in pairs {
        let a = groups[parent].name.clone();
        let b = groups[child].name.clone();
        groups[parent].children.push(b);
        groups[child].parents.push(a);
    }
}
pub fn preference_key(g: &Group) -> Option<String> {
    if !Path::new(&g.path).is_absolute() {
        return None;
    }
    // A stable local identifier avoids storing personal file paths in the preference file.
    let mut hash = 14695981039346656037u64;
    for b in g
        .path
        .to_lowercase()
        .bytes()
        .chain([0, u8::from(g.name == "Gradle daemon")])
    {
        hash = (hash ^ b as u64).wrapping_mul(1099511628211);
    }
    Some(format!("{hash:016x}"))
}
fn file() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Feather")
            .join("preferences-v1.txt"),
    )
}
#[derive(Default)]
pub struct Preferences {
    values: HashMap<String, u8>,
}
impl Preferences {
    fn parse(s: &str) -> Self {
        let mut values = HashMap::new();
        for line in s.lines() {
            if let Some((id, mode)) = line.split_once(' ') {
                if id.len() == 16
                    && id.bytes().all(|b| b.is_ascii_hexdigit())
                    && matches!(mode, "1" | "2" | "3" | "4" | "5" | "6" | "7")
                {
                    values.insert(id.into(), mode.as_bytes()[0] - b'0');
                }
            }
        }
        Self { values }
    }
    pub fn load() -> Self {
        file()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    pub fn assign(&self, g: &mut Group) {
        let flags = preference_key(g)
            .and_then(|k| self.values.get(&k))
            .copied()
            .unwrap_or(0);
        g.keep = flags & 1 != 0;
        g.muted = flags & 2 != 0;
        g.skip_game = flags & 4 != 0;
    }
    pub fn toggle(&mut self, id: String, bit: u8) -> std::io::Result<()> {
        let path = file().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut next = match std::fs::read_to_string(&path) {
            Ok(s) => Self::parse(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        let value = next.values.entry(id).or_default();
        *value ^= bit;
        next.values.retain(|_, v| *v != 0);
        let text = next
            .values
            .iter()
            .map(|(id, flags)| format!("{id} {flags}\n"))
            .collect::<String>();
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temp, text)?;
        std::fs::rename(temp, path)?;
        *self = next;
        Ok(())
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
// File version strings are unverified hints. Query on demand, never load code.
pub fn metadata(path: &str) -> String {
    let fallback = "File details unavailable".to_string();
    if path.as_bytes().get(1) != Some(&b':') || !Path::new(path).is_absolute() {
        return fallback;
    }
    unsafe {
        let filename = wide(path);
        let n = GetFileVersionInfoSizeW(filename.as_ptr(), std::ptr::null_mut());
        if n == 0 || n > 1_048_576 {
            return fallback;
        }
        let mut data = vec![0u64; (n as usize).div_ceil(8)];
        if GetFileVersionInfoW(filename.as_ptr(), 0, n, data.as_mut_ptr().cast()) == 0 {
            return fallback;
        }
        let query = |key: &str, unit: usize| -> Option<&[u16]> {
            let mut raw = std::ptr::null_mut();
            let mut len = 0;
            if VerQueryValueW(data.as_ptr().cast(), wide(key).as_ptr(), &mut raw, &mut len) == 0 {
                return None;
            }
            let start = raw as usize;
            let base = data.as_ptr() as usize;
            let bytes = len as usize * unit;
            if start < base || start % 2 != 0 || start.saturating_add(bytes) > base + data.len() * 8
            {
                return None;
            }
            Some(std::slice::from_raw_parts(raw.cast(), bytes / 2))
        };
        let lang = query(r"\VarFileInfo\Translation", 1)
            .filter(|v| v.len() >= 2)
            .map(|v| format!("{:04x}{:04x}", v[0], v[1]))
            .unwrap_or_else(|| "040904b0".into());
        let mut parts = Vec::new();
        for field in ["ProductName", "CompanyName"] {
            if let Some(v) = query(&format!(r"\StringFileInfo\{lang}\{field}"), 2) {
                let text = String::from_utf16_lossy(v)
                    .chars()
                    .filter(|c| {
                        !c.is_control()
                            && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
                    .take(55)
                    .collect::<String>();
                if !text.is_empty() {
                    parts.push(text)
                }
            }
        }
        if parts.is_empty() {
            fallback
        } else {
            parts.join("   •   ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let lines = include_str!("../knowledge/apps.tsv")
            .lines()
            .filter(|s| !s.starts_with('#') && !s.is_empty())
            .count();
        assert_eq!(catalogue().len(), lines);
        for (file, (name, category, note)) in catalogue() {
            assert!(
                file.ends_with(".exe")
                    && file.to_lowercase() == *file
                    && !name.is_empty()
                    && !category.is_empty()
                    && !note.is_empty()
            );
        }
    }
    #[test]
    fn links_ignore_reused_pids() {
        let mut groups = [
            Group {
                name: "A".into(),
                ids: vec![(1, 0)],
                born: vec![40],
                ..Default::default()
            },
            Group {
                name: "B".into(),
                ids: vec![(2, 1)],
                born: vec![30],
                ..Default::default()
            },
        ];
        link(&mut groups);
        assert!(groups[1].parents.is_empty());
        groups[1].born[0] = 50;
        link(&mut groups);
        assert_eq!(groups[1].parents, ["A"]);
        assert_eq!(groups[0].children, ["B"]);
    }
    #[test]
    fn saved_choices() {
        let mut g = Group {
            path: r"C:\Apps\chrome.exe".into(),
            ids: vec![(10, 9)],
            born: vec![123],
            ..Default::default()
        };
        let key = preference_key(&g).unwrap();
        let prefs = Preferences::parse(&format!("{key} 3\nmalformed"));
        prefs.assign(&mut g);
        assert!(g.keep && g.muted);
        assert!(crate::actions::Plan::from_group(&g).is_none());
        g.path = r"C:\Other\chrome.exe".into();
        prefs.assign(&mut g);
        assert!(!g.keep && !g.muted);
    }
    #[test]
    fn local_metadata() {
        let path =
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\kernel32.dll");
        let name = metadata(path.to_str().unwrap());
        assert!(name.contains("Microsoft"), "{name}");
    }
}
