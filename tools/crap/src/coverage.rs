//! Reads which lines ran from a coverage report in the LCOV format.

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Coverage(HashMap<PathBuf, HashMap<usize, bool>>);

impl Coverage {
    pub fn parse(report: &str) -> Result<Self, String> {
        let mut coverage = Self::default();
        let mut file = PathBuf::new();
        for record in report.lines() {
            if let Some(path) = record.strip_prefix("SF:") {
                file = PathBuf::from(path);
            } else if let Some(data) = record.strip_prefix("DA:") {
                let (line, ran) =
                    line_data(data).ok_or_else(|| format!("invalid record `{record}`"))?;
                coverage
                    .0
                    .entry(file.clone())
                    .or_default()
                    .insert(line, ran);
            }
        }
        Ok(coverage)
    }

    /// The share of these lines that ran, from 0 to 1. `None` if none was measured.
    pub fn share(&self, file: &Path, lines: &RangeInclusive<usize>) -> Option<f64> {
        let measured = self.0.get(file)?;
        let ran: Vec<bool> = lines
            .clone()
            .filter_map(|line| measured.get(&line).copied())
            .collect();
        let total = u32::try_from(ran.len()).ok().filter(|total| *total > 0)?;
        let hits = u32::try_from(ran.iter().filter(|ran| **ran).count()).ok()?;
        Some(f64::from(hits) / f64::from(total))
    }
}

/// `12,3` says that line 12 ran 3 times.
fn line_data(data: &str) -> Option<(usize, bool)> {
    let mut parts = data.split(',');
    let line = parts.next()?.parse().ok()?;
    let count: u64 = parts.next()?.parse().ok()?;
    Some((line, count > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "SF:a.rs\nDA:1,5\nDA:2,0\nDA:4,1\nDA:9,0\nend_of_record\nSF:b.rs\nDA:1,0";

    #[test]
    fn share_counts_only_the_lines_asked_for() {
        let coverage = Coverage::parse(REPORT).unwrap();
        assert_eq!(coverage.share(Path::new("a.rs"), &(1..=2)), Some(0.5));
        assert_eq!(coverage.share(Path::new("a.rs"), &(4..=8)), Some(1.0));
        assert_eq!(coverage.share(Path::new("b.rs"), &(1..=1)), Some(0.0));
    }

    #[test]
    fn what_was_not_measured_has_no_share() {
        let coverage = Coverage::parse(REPORT).unwrap();
        assert_eq!(coverage.share(Path::new("a.rs"), &(5..=8)), None);
        assert_eq!(coverage.share(Path::new("c.rs"), &(1..=1)), None);
    }

    #[test]
    fn a_damaged_report_is_refused() {
        assert!(Coverage::parse("SF:a.rs\nDA:one,1").is_err());
    }
}
