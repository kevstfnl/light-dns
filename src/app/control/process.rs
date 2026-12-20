//! Diagnostics du serveur, lus sur demande ou par la collecte administrative activée.
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Process {
    pub(super) pid: u32,
    version: &'static str,
    os: &'static str,
    arch: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) rss_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) peak_rss_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    data_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) threads: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) cpu_total_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) measurement_error: Option<String>,
}

impl Process {
    pub async fn read() -> Self {
        let mut process = Self {
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            rss_bytes: None,
            peak_rss_bytes: None,
            data_bytes: None,
            threads: None,
            cpu_total_ns: None,
            measurement_error: None,
        };
        #[cfg(target_os = "linux")]
        {
            match tokio::fs::read_to_string("/proc/self/status").await {
                Ok(text) => {
                    process.rss_bytes = field(&text, "VmRSS:", true);
                    process.peak_rss_bytes = field(&text, "VmHWM:", true);
                    process.data_bytes = field(&text, "VmData:", true);
                    process.threads = field(&text, "Threads:", false);
                    if [
                        process.rss_bytes,
                        process.peak_rss_bytes,
                        process.data_bytes,
                        process.threads,
                    ]
                    .contains(&None)
                    {
                        process.measurement_error = Some("mesures /proc incomplètes".into());
                    }
                }
                Err(error) => {
                    process.measurement_error = Some(format!("lecture /proc/self/status : {error}"))
                }
            }
            match tokio::fs::read_to_string("/proc/self/stat").await {
                Ok(text) => {
                    process.cpu_total_ns = cpu_ns(&text, rustix::param::clock_ticks_per_second());
                    if process.cpu_total_ns.is_none() {
                        process
                            .measurement_error
                            .get_or_insert_with(|| "mesure CPU /proc invalide".into());
                    }
                }
                Err(error) => {
                    process
                        .measurement_error
                        .get_or_insert_with(|| format!("lecture /proc/self/stat : {error}"));
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            process.measurement_error =
                Some("mesures CPU/mémoire disponibles sous Linux uniquement".into());
        }
        process
    }
}

#[cfg(any(target_os = "linux", test))]
fn cpu_ns(text: &str, ticks_per_second: u64) -> Option<u64> {
    let tail = text.rsplit_once(')')?.1;
    let mut fields = tail.split_whitespace();
    let user = fields.nth(11)?.parse::<u64>().ok()?;
    let system = fields.next()?.parse::<u64>().ok()?;
    let nanos = u128::from(user.checked_add(system)?)
        .checked_mul(1_000_000_000)?
        .checked_div(u128::from(ticks_per_second))?;
    nanos.try_into().ok()
}

#[cfg(any(target_os = "linux", test))]
fn field(text: &str, prefix: &str, kib: bool) -> Option<u64> {
    let mut parts = text
        .lines()
        .find_map(|line| line.strip_prefix(prefix))?
        .split_whitespace();
    let value = parts.next()?.parse::<u64>().ok()?;
    if kib {
        if parts.next()? != "kB" {
            return None;
        }
        value.checked_mul(1024)
    } else {
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_ticks_handle_parentheses_missing_fields_and_overflow() {
        let stat = "1 (a process ) name) S 0 0 0 0 0 0 0 0 0 0 120 30";
        assert_eq!(cpu_ns(stat, 100), Some(1_500_000_000));
        assert_eq!(cpu_ns(stat, 0), None);
        assert_eq!(cpu_ns("1 (missing) S", 100), None);
        assert_eq!(
            cpu_ns(&stat.replace("120 30", "18446744073709551615 1"), 100),
            None
        );
    }
    #[test]
    fn proc_units_missing_fields_and_overflow_are_explicit() {
        assert_eq!(
            field("VmRSS: 42 kB\nThreads: 5\n", "VmRSS:", true),
            Some(43008)
        );
        assert_eq!(field("Threads: 5\n", "Threads:", false), Some(5));
        for text in [
            "",
            "VmRSS: invalid kB",
            "VmRSS: 12 MB",
            "VmRSS: 18446744073709551615 kB",
        ] {
            assert_eq!(field(text, "VmRSS:", true), None);
        }
    }
}
