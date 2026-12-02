use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Client, Method};
use tokio::sync::mpsc;

use crate::stats::{LoadTestStats, RequestResult};

/// Configuration for a load test execution.
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub url: String,
    pub method: Method,
    pub headers: HeaderMap,
    pub body: Option<String>,
    pub concurrency: usize,
    pub mode: RunMode,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Copy)]
pub enum RunMode {
    Requests(usize),
    Duration(Duration),
}

/// Parses `"Key: Value"` CLI header strings into a `HeaderMap`.
pub fn parse_headers(raw_headers: &[String]) -> Result<HeaderMap> {
    let mut map = HeaderMap::new();
    for raw in raw_headers {
        let (name, value) = raw
            .split_once(':')
            .with_context(|| format!("Invalid header '{raw}'; expected 'Key: Value'"))?;
        let header_name = HeaderName::from_bytes(name.trim().as_bytes())
            .with_context(|| format!("Invalid header name '{name}'"))?;
        let header_value = HeaderValue::from_str(value.trim())
            .with_context(|| format!("Invalid header value for '{name}'"))?;
        map.insert(header_name, header_value);
    }
    Ok(map)
}

/// Runs the load test with `config.concurrency` async workers and returns aggregated stats.
pub async fn run_load_test(config: RunConfig) -> Result<LoadTestStats> {
    let client = Client::builder()
        .timeout(config.timeout)
        .pool_max_idle_per_host(config.concurrency)
        .build()
        .context("Failed to build HTTP client")?;

    let (tx, mut rx) = mpsc::unbounded_channel::<RequestResult>();
    let remaining = Arc::new(AtomicUsize::new(match config.mode {
        RunMode::Requests(n) => n,
        RunMode::Duration(_) => 0,
    }));

    let start = Instant::now();
    let deadline = match config.mode {
        RunMode::Duration(d) => Some(start + d),
        RunMode::Requests(_) => None,
    };

    let mut handles = Vec::with_capacity(config.concurrency);
    for _ in 0..config.concurrency {
        let client = client.clone();
        let tx = tx.clone();
        let remaining = Arc::clone(&remaining);
        let url = config.url.clone();
        let method = config.method.clone();
        let headers = config.headers.clone();
        let body = config.body.clone();

        handles.push(tokio::spawn(async move {
            loop {
                if let Some(end) = deadline {
                    if Instant::now() >= end {
                        break;
                    }
                } else {
                    // Atomically claim one request slot; stop when none remain.
                    let prev = remaining
                        .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_sub(1));
                    if prev.is_err() {
                        break;
                    }
                }

                let result = execute_request(&client, &method, &url, &headers, body.as_deref()).await;
                if tx.send(result).is_err() {
                    break;
                }
            }
        }));
    }

    // Drop the original sender so `rx.recv()` terminates once all workers finish.
    drop(tx);

    let mut results = Vec::new();
    while let Some(res) = rx.recv().await {
        results.push(res);
    }

    for handle in handles {
        let _ = handle.await;
    }

    Ok(LoadTestStats::from_results(&results, start.elapsed()))
}

async fn execute_request(
    client: &Client,
    method: &Method,
    url: &str,
    headers: &HeaderMap,
    body: Option<&str>,
) -> RequestResult {
    let mut req = client.request(method.clone(), url).headers(headers.clone());
    if let Some(payload) = body {
        req = req.body(payload.to_string());
    }

    let req_start = Instant::now();
    match req.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            // Drain body so the connection can be reused by the pool.
            let _ = resp.bytes().await;
            RequestResult {
                latency: req_start.elapsed(),
                status: Some(status),
                error: None,
            }
        }
        Err(err) => RequestResult {
            latency: req_start.elapsed(),
            status: None,
            error: Some(err.to_string()),
        },
    }
}
