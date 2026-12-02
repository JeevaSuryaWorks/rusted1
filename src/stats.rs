use std::collections::BTreeMap;
use std::time::Duration;

/// Outcome of a single HTTP request.
#[derive(Debug, Clone)]
pub struct RequestResult {
    pub latency: Duration,
    pub status: Option<u16>,
    pub error: Option<String>,
}

/// Aggregated statistics for a completed load test run.
#[derive(Debug)]
pub struct LoadTestStats {
    pub total_requests: usize,
    pub successful_requests: usize,
    pub failed_requests: usize,
    pub total_duration: Duration,
    pub requests_per_sec: f64,
    pub min_latency: Duration,
    pub max_latency: Duration,
    pub avg_latency: Duration,
    pub p50_latency: Duration,
    pub p90_latency: Duration,
    pub p95_latency: Duration,
    pub p99_latency: Duration,
    pub status_codes: BTreeMap<u16, usize>,
    pub errors: BTreeMap<String, usize>,
}

impl LoadTestStats {
    /// Computes summary metrics from raw request outcomes and total wall-clock duration.
    pub fn from_results(results: &[RequestResult], total_duration: Duration) -> Self {
        let total_requests = results.len();
        let mut successful_requests = 0usize;
        let mut failed_requests = 0usize;
        let mut status_codes = BTreeMap::new();
        let mut errors = BTreeMap::new();
        let mut latencies: Vec<Duration> = Vec::with_capacity(total_requests);

        for r in results {
            latencies.push(r.latency);
            if let Some(code) = r.status {
                if (200..400).contains(&code) {
                    successful_requests += 1;
                } else {
                    failed_requests += 1;
                }
                *status_codes.entry(code).or_insert(0) += 1;
            } else {
                failed_requests += 1;
                let msg = r
                    .error
                    .clone()
                    .unwrap_or_else(|| "Unknown error".to_string());
                *errors.entry(msg).or_insert(0) += 1;
            }
        }

        latencies.sort_unstable();

        let (min_latency, max_latency, avg_latency) = if latencies.is_empty() {
            (Duration::ZERO, Duration::ZERO, Duration::ZERO)
        } else {
            let sum: Duration = latencies.iter().copied().sum();
            (
                latencies[0],
                latencies[latencies.len() - 1],
                sum / latencies.len() as u32,
            )
        };

        let secs = total_duration.as_secs_f64();
        let requests_per_sec = if secs > 0.0 {
            total_requests as f64 / secs
        } else {
            0.0
        };

        Self {
            total_requests,
            successful_requests,
            failed_requests,
            total_duration,
            requests_per_sec,
            min_latency,
            max_latency,
            avg_latency,
            p50_latency: percentile(&latencies, 50.0),
            p90_latency: percentile(&latencies, 90.0),
            p95_latency: percentile(&latencies, 95.0),
            p99_latency: percentile(&latencies, 99.0),
            status_codes,
            errors,
        }
    }
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let rank = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_percentiles_and_counts() {
        let results: Vec<RequestResult> = (1..=100)
            .map(|ms| RequestResult {
                latency: Duration::from_millis(ms),
                status: Some(if ms <= 95 { 200 } else { 500 }),
                error: None,
            })
            .collect();

        let stats = LoadTestStats::from_results(&results, Duration::from_secs(2));
        assert_eq!(stats.total_requests, 100);
        assert_eq!(stats.successful_requests, 95);
        assert_eq!(stats.failed_requests, 5);
        assert_eq!(stats.min_latency, Duration::from_millis(1));
        assert_eq!(stats.max_latency, Duration::from_millis(100));
        assert_eq!(stats.p50_latency, Duration::from_millis(50));
        assert_eq!(stats.p95_latency, Duration::from_millis(95));
        assert_eq!(stats.p99_latency, Duration::from_millis(99));
        assert!((stats.requests_per_sec - 50.0).abs() < f64::EPSILON);
    }

    #[test]
    fn handles_empty_results() {
        let stats = LoadTestStats::from_results(&[], Duration::from_secs(1));
        assert_eq!(stats.total_requests, 0);
        assert_eq!(stats.p50_latency, Duration::ZERO);
        assert_eq!(stats.requests_per_sec, 0.0);
    }
}
