mod metrics;
mod process;
mod socket;

use super::cli::Command;
use crate::{config::Config, dns::server::DnsControl};
use socket::{Listener, read_frame};
use std::{io, path::PathBuf, sync::Arc, time::Duration};
use tokio::{io::AsyncWriteExt, net::UnixStream, task::JoinSet, time::timeout};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_CLIENTS: usize = 8;

pub(super) struct ControlServer {
    listener: Listener,
    clients: JoinSet<()>,
    metrics: Arc<metrics::Metrics>,
}

impl ControlServer {
    pub async fn bind(path: PathBuf) -> io::Result<Self> {
        Ok(Self {
            listener: Listener::bind(path).await?,
            clients: JoinSet::new(),
            metrics: Arc::new(metrics::Metrics::default()),
        })
    }

    pub async fn run(&mut self, control: DnsControl, config: PathBuf) -> io::Result<()> {
        let metrics = self.metrics.clone();
        let sampler = metrics.run(control.clone());
        tokio::pin!(sampler);
        loop {
            tokio::select! {
                _ = &mut sampler => return Err(io::Error::other("collecte des mesures interrompue")),
                accepted = self.listener.accept(), if self.clients.len() < MAX_CLIENTS => {
                    let mut stream = accepted?;
                    let control = control.clone();
                    let config = config.clone();
                    let metrics = self.metrics.clone();
                    self.clients.spawn(async move {
                        let result = timeout(COMMAND_TIMEOUT, execute(&mut stream, &control, &metrics, config)).await;
                        let result = match result {
                            Ok(result) => result,
                            Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, "commande expirée")),
                        };
                        let response = match result {
                            Ok(body) => format!("OK\n{body}"),
                            Err(error) => format!("ERR\n{error}\n"),
                        };
                        let _ = timeout(IO_TIMEOUT, stream.write_all(response.as_bytes())).await;
                    });
                }
                _ = self.clients.join_next(), if !self.clients.is_empty() => {}
            }
        }
    }

    pub async fn shutdown(&mut self) {
        self.clients.abort_all();
        while self.clients.join_next().await.is_some() {}
    }
}

async fn execute(
    stream: &mut UnixStream,
    control: &DnsControl,
    metrics: &metrics::Metrics,
    config: PathBuf,
) -> io::Result<String> {
    let command = timeout(IO_TIMEOUT, read_frame(stream, 64)).await??;
    match command.as_slice() {
        b"metrics enable\n" => {
            metrics.enable().await;
            Ok("collecte des mesures activée\n".into())
        }
        b"metrics disable\n" => {
            metrics.disable().await;
            Ok("collecte des mesures désactivée ; historique conservé\n".into())
        }
        b"metrics status\n" => metrics.status().await,
        b"metrics export\n" => metrics.export().await,
        b"cache status\n" => {
            toml::to_string(&control.cache_status().await).map_err(io::Error::other)
        }
        b"cache clear\n" => {
            control.clear_cache().await;
            Ok("cache DNS vidé\n".into())
        }
        b"reload\n" => {
            // La lecture TOML et son parsing ne bloquent pas les workers DNS.
            let config = tokio::task::spawn_blocking(move || Config::load_from(&config))
                .await
                .map_err(io::Error::other)?
                .map_err(io::Error::other)?;
            control.reload(config).await?;
            tracing::info!("configuration rechargée ; cache DNS remplacé");
            Ok("configuration rechargée\n".into())
        }
        b"health\n" | b"health upstream\n" => {
            control.health(command == b"health upstream\n").await?;
            Ok("DNS disponible\n".into())
        }
        b"stats\n" => {
            let mut stats =
                toml::Table::try_from(control.stats().await).map_err(io::Error::other)?;
            stats.insert(
                "process".into(),
                toml::Value::try_from(process::Process::read().await).map_err(io::Error::other)?,
            );
            toml::to_string(&stats).map_err(io::Error::other)
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "commande de contrôle inconnue",
        )),
    }
}

pub(super) async fn request(path: PathBuf, command: &Command) -> io::Result<String> {
    let text = match command {
        Command::CacheStatus => b"cache status\n".as_slice(),
        Command::ClearCache => b"cache clear\n".as_slice(),
        Command::Reload => b"reload\n".as_slice(),
        Command::Stats => b"stats\n".as_slice(),
        Command::MetricsEnable => b"metrics enable\n".as_slice(),
        Command::MetricsDisable => b"metrics disable\n".as_slice(),
        Command::MetricsStatus => b"metrics status\n".as_slice(),
        Command::MetricsExport => b"metrics export\n".as_slice(),
        Command::Health(false) => b"health\n".as_slice(),
        Command::Health(true) => b"health upstream\n".as_slice(),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "commande non administrative",
            ));
        }
    };
    timeout(COMMAND_TIMEOUT + IO_TIMEOUT, async {
        let mut stream = UnixStream::connect(&path).await.map_err(|error| io::Error::new(error.kind(), format!("connexion à {} : {error}. Vérifier que le service est démarré et la socket accessible ; utiliser --socket pour choisir une instance.", path.display())))?;
        stream.write_all(text).await?;
        let max = if matches!(command, Command::MetricsExport) { metrics::MAX_EXPORT_BYTES + 3 } else { 16384 };
        let response = socket::read_response(&mut stream, max as u64).await?;
        if let Some(body) = response.strip_prefix("OK\n") {
            Ok(body.to_owned())
        } else if let Some(error) = response.strip_prefix("ERR\n") {
            Err(io::Error::other(error.trim_end().to_owned()))
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "réponse de contrôle invalide",
            ))
        }
    })
    .await?
}
