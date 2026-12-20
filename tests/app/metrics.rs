use super::*;

#[tokio::test]
async fn enabling_before_sampler_start_takes_only_one_initial_sample() -> io::Result<()> {
    let mut config = crate::config::Config::from_toml("[dns]\nlisten = '127.0.0.1:1053'\nupstreams = ['127.0.0.1:9']\n[filtering]\nenabled = false\n[rewrites]\n").map_err(io::Error::other)?;
    config.dns.listen.set_port(0);
    let (mut server, _) = crate::dns::server::bind(config).await?;
    let metrics = std::sync::Arc::new(Metrics::default());
    metrics.enable().await;
    let sampler = metrics.clone();
    let control = server.control();
    let task = tokio::spawn(async move { sampler.run(control).await });
    let deadline = Instant::now() + Duration::from_secs(3);
    while metrics.state.lock().await.samples.is_empty() {
        assert!(Instant::now() < deadline, "première mesure absente");
        sleep(Duration::from_millis(10)).await;
    }
    sleep(Duration::from_millis(100)).await;
    assert_eq!(metrics.state.lock().await.samples.len(), 1);
    metrics.disable().await;
    task.abort();
    let _ = task.await;
    server
        .shutdown_gracefully()
        .await
        .map_err(io::Error::other)?;
    Ok(())
}

async fn sample() -> Sample {
    Sample {
        timestamp_unix_ms: 123,
        elapsed_ms: 10,
        stats: ServerStats {
            uptime_secs: u64::MAX,
            requests: u64::MAX,
            local_answers: u64::MAX,
            blocked: u64::MAX,
            cache_hits: u64::MAX,
            forwarded: u64::MAX,
            errors: u64::MAX,
            upstream_failures: u64::MAX,
            upstream_skipped: u64::MAX,
            upstream_probes: u64::MAX,
            cname_blocked: u64::MAX,
            rewritten: u64::MAX,
            reloads: u64::MAX,
            cache_clears: u64::MAX,
            filter_rules: usize::MAX,
            cache_entries: u64::MAX,
            cache_estimated_bytes: u64::MAX,
        },
        process: Process::read().await,
    }
}

#[tokio::test]
async fn disabled_history_session_changes_and_capacity_are_explicit() -> io::Result<()> {
    let metrics = Metrics::default();
    assert_eq!(metrics.export().await?, HEADER);
    let status: toml::Table = toml::from_str(&metrics.status().await?).map_err(io::Error::other)?;
    assert_eq!(status["enabled"].as_bool(), Some(false));
    metrics.enable().await;
    let generation = metrics.state.lock().await.generation;
    let template = sample().await;
    for id in 0..CAPACITY + 2 {
        let mut next = sample().await;
        next.elapsed_ms = id as u128;
        metrics.record(generation, Some(next)).await;
    }
    let state = metrics.state.lock().await;
    assert_eq!(state.samples.len(), CAPACITY);
    assert_eq!(state.evicted, 2);
    assert_eq!(state.samples.front().map(|s| s.elapsed_ms), Some(2));
    drop(state);
    let export = metrics.export().await?;
    assert_eq!(export.lines().count(), CAPACITY + 1);
    assert!(export.len() < MAX_EXPORT_BYTES);
    metrics.enable().await; // Activation répétée sans effacer une session active.
    assert_eq!(metrics.export().await?, export);
    metrics.disable().await;
    metrics.record(generation, Some(template)).await;
    assert_eq!(metrics.export().await?, export);
    metrics.enable().await;
    metrics.record(generation, Some(sample().await)).await;
    assert_eq!(metrics.export().await?, HEADER);
    let current = metrics.state.lock().await.generation;
    metrics.record(current, None).await;
    assert_eq!(metrics.state.lock().await.failures, 1);
    Ok(())
}

#[tokio::test]
async fn maximum_numeric_csv_rows_fit_the_control_response_limit() -> io::Result<()> {
    let metrics = Metrics::default();
    metrics.enable().await;
    let generation = metrics.state.lock().await.generation;
    for _ in 0..CAPACITY {
        let mut next = sample().await;
        next.timestamp_unix_ms = u128::MAX;
        next.elapsed_ms = u128::MAX;
        next.stats.requests = u64::MAX;
        next.process.pid = u32::MAX;
        next.process.cpu_total_ns = Some(u64::MAX);
        next.process.rss_bytes = Some(u64::MAX);
        next.process.peak_rss_bytes = Some(u64::MAX);
        next.process.threads = Some(u64::MAX);
        next.process.measurement_error = Some("fixture".into());
        metrics.record(generation, Some(next)).await;
    }
    let csv = metrics.export().await?;
    assert!(csv.len() <= MAX_EXPORT_BYTES);
    assert_eq!(csv.lines().count(), CAPACITY + 1);
    Ok(())
}

#[tokio::test]
async fn missing_process_measurements_are_empty_csv_cells() -> io::Result<()> {
    let metrics = Metrics::default();
    metrics.enable().await;
    let generation = metrics.state.lock().await.generation;
    let mut next = sample().await;
    next.process.cpu_total_ns = None;
    next.process.rss_bytes = None;
    next.process.measurement_error = Some("indisponible".into());
    metrics.record(generation, Some(next)).await;
    let csv = metrics.export().await?;
    let mut lines = csv.lines();
    let columns: Vec<_> = lines
        .next()
        .ok_or_else(|| io::Error::other("en-tête absent"))?
        .split(',')
        .collect();
    let row: Vec<_> = lines
        .next()
        .ok_or_else(|| io::Error::other("ligne absente"))?
        .split(',')
        .collect();
    for (name, value) in columns.iter().zip(row) {
        if matches!(*name, "cpu_total_ns" | "rss_bytes") {
            assert_eq!(value, "");
        }
        if *name == "measurement_error" {
            assert_eq!(value, "1");
        }
    }
    assert_eq!(metrics.state.lock().await.failures, 1);
    Ok(())
}
