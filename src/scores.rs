//! Top five scores per table, one number per line.
use std::path::PathBuf;

pub fn dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("tui-pinball"))
}

pub fn load(dir: &Option<PathBuf>, key: &str) -> Vec<u64> {
    let Some(d) = dir else { return vec![] };
    let mut v: Vec<u64> = std::fs::read_to_string(d.join(key))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    v.truncate(5);
    v
}

/// Record a score; returns its rank from 0 if it made the list.
pub fn record(dir: &Option<PathBuf>, key: &str, score: u64) -> Option<usize> {
    if score == 0 {
        return None;
    }
    let mut v = load(dir, key);
    let rank = v.iter().take_while(|s| **s >= score).count();
    if rank >= 5 {
        return None;
    }
    v.insert(rank, score);
    v.truncate(5);
    let d = dir.as_ref()?;
    std::fs::create_dir_all(d).ok()?;
    let text: String = v.iter().map(|s| format!("{s}\n")).collect();
    // Write beside, then rename, so a crash cannot truncate the list.
    let tmp = d.join(format!("{key}.tmp"));
    std::fs::write(&tmp, text).ok()?;
    std::fs::rename(&tmp, d.join(key)).ok()?;
    Some(rank)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_best_five() {
        let p = std::env::temp_dir().join(format!("tui-pinball-test-{}", std::process::id()));
        let d = Some(p.clone());
        for s in [50, 10, 40, 20, 30] {
            assert!(super::record(&d, "t", s).is_some());
        }
        assert_eq!(super::record(&d, "t", 5), None);
        assert_eq!(super::record(&d, "t", 45), Some(1));
        assert_eq!(super::load(&d, "t"), [50, 45, 40, 30, 20]);
        std::fs::remove_dir_all(p).unwrap();
    }
}
