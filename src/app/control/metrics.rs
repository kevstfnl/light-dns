//! Échantillonnage administratif borné, sans instrumentation des requêtes DNS.
use super::process::Process;
use crate::dns::server::{DnsControl, ServerStats};
use serde::Serialize;
use std::{
    collections::VecDeque,
    fmt::Write,
    io,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{Mutex, watch},
    time::{Instant, sleep, timeout},
};

const INTERVAL: Duration = Duration::from_secs(5);
const CAPACITY: usize = 720;
// 720 lignes de valeurs numériques bornées, sans chaînes venant du réseau.
pub(super) const MAX_EXPORT_BYTES: usize = 512 * 1024;
const HEADER: &str = "timestamp_unix_ms,elapsed_ms,pid,cpu_total_ns,rss_bytes,peak_rss_bytes,threads,uptime_secs,requests,errors,blocked,cache_hits,forwarded,local_answers,upstream_failures,upstream_skipped,upstream_probes,cname_blocked,rewritten,reloads,cache_clears,cache_entries,cache_estimated_bytes,filter_rules,measurement_error\n";

pub(super) struct Metrics {
    state: Mutex<State>,
    changed: watch::Sender<bool>,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            state: Mutex::new(State::default()),
            changed: watch::channel(false).0,
        }
    }
}

#[derive(Default)]
struct State {
    enabled: bool,
    generation: u64,
    started: Option<Instant>,
    samples: VecDeque<Sample>,
    failures: u64,
    evicted: u64,
}

struct Sample {
    timestamp_unix_ms: u128,
    elapsed_ms: u128,
    stats: ServerStats,
    process: Process,
}

#[derive(Serialize)]
struct Status {
    enabled: bool,
    interval_secs: u64,
    capacity: usize,
    samples: usize,
    measurement_failures: u64,
    evicted_samples: u64,
}

impl Metrics {
    pub async fn enable(&self) {
        let mut state = self.state.lock().await;
        if !state.enabled {
            state.enabled = true;
            state.generation = state.generation.wrapping_add(1);
            state.started = Some(Instant::now());
            state.samples.clear();
            state.failures = 0;
            state.evicted = 0;
            self.changed.send_replace(true);
        }
    }

    pub async fn disable(&self) {
        let mut state = self.state.lock().await;
        state.enabled = false;
        state.generation = state.generation.wrapping_add(1);
        self.changed.send_replace(false);
    }

    pub async fn status(&self) -> io::Result<String> {
        let state = self.state.lock().await;
        toml::to_string(&Status {
            enabled: state.enabled,
            interval_secs: INTERVAL.as_secs(),
            capacity: CAPACITY,
            samples: state.samples.len(),
            measurement_failures: state.failures,
            evicted_samples: state.evicted,
        })
        .map_err(io::Error::other)
    }

    pub async fn export(&self) -> io::Result<String> {
        let state = self.state.lock().await;
        let mut csv = HEADER.to_owned();
        for sample in &state.samples {
            let stats = &sample.stats;
            let process = &sample.process;
            let optional = |value: Option<u64>| value.map(|v| v.to_string()).unwrap_or_default();
            writeln!(
                csv,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                sample.timestamp_unix_ms,
                sample.elapsed_ms,
                process.pid,
                optional(process.cpu_total_ns),
                optional(process.rss_bytes),
                optional(process.peak_rss_bytes),
                optional(process.threads),
                stats.uptime_secs,
                stats.requests,
                stats.errors,
                stats.blocked,
                stats.cache_hits,
                stats.forwarded,
                stats.local_answers,
                stats.upstream_failures,
                stats.upstream_skipped,
                stats.upstream_probes,
                stats.cname_blocked,
                stats.rewritten,
                stats.reloads,
                stats.cache_clears,
                stats.cache_entries,
                stats.cache_estimated_bytes,
                stats.filter_rules,
                u8::from(process.measurement_error.is_some()),
            )
            .map_err(io::Error::other)?;
        }
        if csv.len() > MAX_EXPORT_BYTES {
            return Err(io::Error::other("export des mesures trop volumineux"));
        }
        Ok(csv)
    }

    // L'identité de session évite une publication tardive après disable/enable.
    async fn record(&self, generation: u64, sample: Option<Sample>) {
        let mut state = self.state.lock().await;
        if !state.enabled || state.generation != generation {
            return;
        }
        let Some(sample) = sample else {
            state.failures = state.failures.saturating_add(1);
            return;
        };
        if sample.process.measurement_error.is_some() {
            state.failures = state.failures.saturating_add(1);
        }
        if state.samples.len() == CAPACITY {
            state.samples.pop_front();
            state.evicted = state.evicted.saturating_add(1);
        }
        state.samples.push_back(sample);
    }

    pub async fn run(&self, control: DnsControl) {
        let mut changed = self.changed.subscribe();
        loop {
            let (enabled, generation, started) = {
                let state = self.state.lock().await;
                // Consommer la notification sous le même verrou que l'état évite
                // une seconde mesure immédiate si enable a précédé le sampler.
                let _seen = *changed.borrow_and_update();
                (state.enabled, state.generation, state.started)
            };
            let Some(started) = started.filter(|_| enabled) else {
                if changed.changed().await.is_err() {
                    return;
                }
                continue;
            };
            let collected = timeout(Duration::from_secs(2), async {
                let stats = control.stats().await;
                let process = Process::read().await;
                Some(Sample {
                    timestamp_unix_ms: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_millis(),
                    elapsed_ms: started.elapsed().as_millis(),
                    stats,
                    process,
                })
            })
            .await
            .ok()
            .flatten();
            self.record(generation, collected).await;
            tokio::select! {
                _ = sleep(INTERVAL) => {}
                result = changed.changed() => { if result.is_err() { return; } }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/app/metrics.rs"]
mod tests;
