mod runner;
mod stats;

use std::time::Duration;

use anyhow::{bail, Context, Result};
use clap::Parser;
use reqwest::Method;

use runner::{parse_headers, run_load_test, RunConfig, RunMode};
use stats::LoadTestStats;

/// A lightweight concurrent HTTP load tester.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Cli {
    /// Target URL to benchmark (e.g. https://httpbin.org/get)
    url: String,

    /// Total number of requests to send (ignored if --duration is set)
    #[arg(short = 'n', long, default_value_t = 100)]
    requests: usize,

    /// Number of concurrent workers
    #[arg(short = 'c', long, default_value_t = 10)]
    concurrency: usize,

    /// Run for a fixed duration in seconds (overrides --requests)
    #[arg(short = 'd', long)]
    duration: Option<u64>,

    /// HTTP method (GET, POST, PUT, DELETE, etc.)
    #[arg(short = 'm', long, default_value = "GET")]
    method: String,

    /// Custom HTTP header in 'Key: Value' format (repeatable)
    #[arg(short = 'H', long = "header")]
    headers: Vec<String>,

    /// Optional request body
    #[arg(short = 'b', long)]
    body: Option<String>,

    /// Per-request timeout in seconds
    #[arg(short = 't', long, default_value_t = 10)]
    timeout: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.concurrency == 0 {
        bail!("--concurrency must be at least 1");
    }

    let method: Method = cli
        .method
        .to_uppercase()
        .parse()
        .with_context(|| format!("Invalid HTTP method '{}'", cli.method))?;

    let headers = parse_headers(&cli.headers)?;
    let mode = match cli.duration {
        Some(secs) if secs == 0 => bail!("--duration must be at least 1 second"),
        Some(secs) => RunMode::Duration(Duration::from_secs(secs)),
        None => RunMode::Requests(cli.requests),
    };

    println!(
        "Running {} {} with {} concurrent workers...",
        method, cli.url, cli.concurrency
    );

    let config = RunConfig {
        url: cli.url,
        method,
        headers,
        body: cli.body,
        concurrency: cli.concurrency,
        mode,
        timeout: Duration::from_secs(cli.timeout),
    };

    let report = run_load_test(config).await?;
    print_report(&report);

    Ok(())
}

fn print_report(stats: &LoadTestStats) {
    println!("\n=== Load Test Summary ===");
    println!("Total requests : {}", stats.total_requests);
    println!("Successful     : {}", stats.successful_requests);
    println!("Failed         : {}", stats.failed_requests);
    println!("Total time     : {:.2?}", stats.total_duration);
    println!("Throughput     : {:.2} req/s", stats.requests_per_sec);

    println!("\n--- Latency ---");
    println!("Min  : {:.2?}", stats.min_latency);
    println!("Avg  : {:.2?}", stats.avg_latency);
    println!("p50  : {:.2?}", stats.p50_latency);
    println!("p90  : {:.2?}", stats.p90_latency);
    println!("p95  : {:.2?}", stats.p95_latency);
    println!("p99  : {:.2?}", stats.p99_latency);
    println!("Max  : {:.2?}", stats.max_latency);

    if !stats.status_codes.is_empty() {
        println!("\n--- Status Codes ---");
        for (code, count) in &stats.status_codes {
            println!("{code}: {count}");
        }
    }

    if !stats.errors.is_empty() {
        println!("\n--- Errors ---");
        for (err, count) in &stats.errors {
            println!("{count}x {err}");
        }
    }
}
