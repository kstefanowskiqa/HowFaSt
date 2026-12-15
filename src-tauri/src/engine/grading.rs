use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SteadinessGrade {
    #[serde(rename = "A+")]
    APlus,
    A,
    B,
    C,
    D,
    F,
}

impl SteadinessGrade {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::APlus => "A+",
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::F => "F",
        }
    }

    fn downgrade(self, steps: u8) -> Self {
        let order = [Self::APlus, Self::A, Self::B, Self::C, Self::D, Self::F];
        let idx = order.iter().position(|g| *g == self).unwrap_or(5);
        order[(idx + steps as usize).min(order.len() - 1)]
    }
}

#[derive(Debug, Clone, Default)]
pub struct LatencyStats {
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub jitter_ms: f64,
    pub total_probes: usize,
    pub lost_probes: usize,
    pub loss_pct: f64,
}

pub fn compute_latency_stats(samples: &[Option<f64>]) -> LatencyStats {
    let total_probes = samples.len();
    if total_probes == 0 {
        return LatencyStats::default();
    }

    let valid: Vec<f64> = samples.iter().filter_map(|s| *s).collect();
    let lost_probes = total_probes - valid.len();
    let loss_pct = (lost_probes as f64 / total_probes as f64) * 100.0;

    if valid.is_empty() {
        return LatencyStats {
            median_ms: None,
            p95_ms: None,
            jitter_ms: 0.0,
            total_probes,
            lost_probes,
            loss_pct,
        };
    }

    let jitter_ms = if valid.len() >= 2 {
        let sum_diff: f64 = valid.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        sum_diff / (valid.len() - 1) as f64
    } else {
        0.0
    };

    let mut sorted = valid;
    sorted.sort_by(|a, b| a.total_cmp(b));

    let mid = sorted.len() / 2;
    let median_ms = if sorted.len() % 2 == 0 {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    };

    let p95_idx = ((sorted.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    let p95_ms = sorted[p95_idx];

    LatencyStats {
        median_ms: Some(median_ms),
        p95_ms: Some(p95_ms),
        jitter_ms,
        total_probes,
        lost_probes,
        loss_pct,
    }
}

/// Evaluates Bufferbloat and link steadiness on an A+..F scale.
pub fn calculate_grade(
    dl_bloat_ms: f64,
    ul_bloat_ms: f64,
    probe_loss_pct: f64,
    tcp_retrans_pct: Option<f64>,
) -> SteadinessGrade {
    let worst_bloat = dl_bloat_ms.max(ul_bloat_ms).max(0.0);

    let mut grade = if worst_bloat < 5.0 {
        SteadinessGrade::APlus
    } else if worst_bloat < 30.0 {
        SteadinessGrade::A
    } else if worst_bloat < 60.0 {
        SteadinessGrade::B
    } else if worst_bloat < 150.0 {
        SteadinessGrade::C
    } else if worst_bloat < 400.0 {
        SteadinessGrade::D
    } else {
        SteadinessGrade::F
    };

    if probe_loss_pct >= 5.0 {
        grade = grade.max(SteadinessGrade::D);
        if probe_loss_pct >= 15.0 {
            grade = SteadinessGrade::F;
        }
    } else if probe_loss_pct >= 2.0 {
        grade = grade.downgrade(1);
    }

    if let Some(retrans) = tcp_retrans_pct {
        if retrans >= 5.0 {
            grade = grade.downgrade(2);
        } else if retrans >= 2.0 {
            grade = grade.downgrade(1);
        }
    }

    grade
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latency_stats_median_and_jitter() {
        let samples = vec![Some(10.0), Some(12.0), Some(14.0), None, Some(16.0)];
        let stats = compute_latency_stats(&samples);
        assert_eq!(stats.median_ms, Some(13.0));
        assert!((stats.jitter_ms - 2.0).abs() < 0.001);
        assert_eq!(stats.lost_probes, 1);
        assert!((stats.loss_pct - 20.0).abs() < 0.001);
    }

    #[test]
    fn test_grade_boundaries_and_penalties() {
        assert_eq!(calculate_grade(3.0, 4.0, 0.0, Some(0.1)), SteadinessGrade::APlus);
        assert_eq!(calculate_grade(25.0, 10.0, 0.0, None), SteadinessGrade::A);
        assert_eq!(calculate_grade(25.0, 10.0, 2.5, None), SteadinessGrade::B);
        assert_eq!(calculate_grade(120.0, 80.0, 0.0, None), SteadinessGrade::C);
        assert_eq!(calculate_grade(450.0, 20.0, 0.0, None), SteadinessGrade::F);
    }
}
