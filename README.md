# HTTP Load Tester (`http-load-tester`)

A fast, lightweight concurrent HTTP load testing CLI written in Rust using `tokio`, `reqwest`, and `clap`.

## Features

- Concurrent requests with configurable worker count (`-c` / `--concurrency`)
- Fixed request count (`-n` / `--requests`) or duration-based runs (`-d` / `--duration`)
- Supports custom HTTP methods (`GET`, `POST`, `PUT`, `DELETE`, etc.), headers, and request bodies
- Reports throughput (req/s), status code breakdown, error counts, and latency percentiles (`p50`, `p90`, `p95`, `p99`)

## Prerequisites

Install Rust via [rustup.rs](https://rustup.rs/) (or on Windows with `winget install Rustlang.Rustup`).

## Usage

```bash
# Send 200 GET requests with 20 concurrent workers
cargo run --release -- https://httpbin.org/get -n 200 -c 20

# Run for 10 seconds with 10 concurrent workers
cargo run --release -- https://httpbin.org/get -d 10 -c 10

# Send POST requests with JSON body and custom header
cargo run --release -- https://httpbin.org/post -m POST -n 50 -c 5 \
  -H "Content-Type: application/json" \
  -b '{"hello":"world"}'

# Or run the compiled release binary directly
./target/release/http-load-tester https://github.com -n 50 -c 10
```

## Project Structure

- `src/main.rs` — CLI argument parsing and report formatting
- `src/runner.rs` — Async worker pool and HTTP request execution
- `src/stats.rs` — Latency percentile and throughput calculations + unit tests
