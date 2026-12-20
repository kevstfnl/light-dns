use std::{ffi::OsString, io, path::PathBuf};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Format {
    #[default]
    Auto,
    Table,
    Toml,
}

pub(super) const HELP: &str = "light-dns  —  Serveur DNS local

Usage : light-dns [OPTIONS] [COMMANDE]

Serveur :
  serve                 Démarrer le serveur (commande par défaut)
  health                Vérifier le DNS local en UDP et TCP
  health --upstream     Vérifier aussi une résolution via les upstreams

Administration :
  stats                 Trafic, erreurs, filtrage et mémoire du serveur
  cache status          Occupation, limites et compteurs du cache DNS
  cache clear           Vider le cache DNS actif
  reload                Relire le TOML et remplacer le cache DNS
  metrics enable        Activer la collecte locale (toutes les 5 secondes)
  metrics disable       Arrêter la collecte en conservant l'historique
  metrics status        État de la collecte et limites (TOML)
  metrics export        Exporter l'historique en CSV sur stdout

Gestion Alpine :
  install               Installer le service (root)
  update --check        Vérifier les versions installée et disponible
  update                Mettre à jour le service (root)
  update --version VER  Installer une version précise (root)
  uninstall [--purge]   Désinstaller le service (root)
  version               Afficher la version du binaire

Options :
  --config CHEMIN       Fichier serveur (défaut : config.toml)
  --socket CHEMIN       Socket de contrôle explicite
  --format FORMAT       stats/cache status : auto, table ou toml
  --no-color            Désactiver les couleurs (ou définir NO_COLOR)
  -h, --help            Afficher cette aide

Exemples :
  light-dns stats
  light-dns stats --format toml > stats.toml
  light-dns cache status --format table
  light-dns --socket /run/light-dns/control.sock health --upstream

En terminal : tableaux ; sortie redirigée : TOML pour stats/cache status.
Les compteurs sont cumulés depuis le démarrage, pas un état de santé actuel.
Administration : socket locale si présente, sinon /run/light-dns/control.sock.
Une socket choisie indisponible ne provoque aucun changement d’instance.
Les commandes d’administration ne chargent pas le TOML.
";

pub(super) enum Command {
    Serve,
    ClearCache,
    CacheStatus,
    Reload,
    Stats,
    MetricsEnable,
    MetricsDisable,
    MetricsStatus,
    MetricsExport,
    Health(bool),
    Help,
    Version,
    Install,
    Update {
        check: bool,
        version: Option<String>,
    },
    Uninstall(bool),
}

pub(super) struct Arguments {
    pub config: PathBuf,
    pub socket: PathBuf,
    pub command: Command,
    pub format: Format,
    pub no_color: bool,
}

impl Arguments {
    pub fn parse(args: impl Iterator<Item = OsString>) -> io::Result<Self> {
        let mut config = PathBuf::from("config.toml");
        let mut socket = None;
        let mut format = Format::Auto;
        let args: Vec<_> = args.collect();
        let mut no_color = args.iter().any(|arg| arg == "--no-color");
        let mut words = Vec::new();
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            if arg == "--help" || arg == "-h" {
                return Ok(Self {
                    config,
                    socket: socket.unwrap_or_else(|| PathBuf::from("light-dns.sock")),
                    command: Command::Help,
                    format,
                    no_color,
                });
            }
            if arg == "--no-color" {
                no_color = true;
            } else if arg == "--format" {
                format = match args.next().as_deref().and_then(|value| value.to_str()) {
                    Some("auto") => Format::Auto,
                    Some("table") => Format::Table,
                    Some("toml") => Format::Toml,
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "--format attend auto, table ou toml",
                        ));
                    }
                };
            } else if arg == "--config" || arg == "--socket" {
                let value = args
                    .next()
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "chemin manquant après l'option",
                        )
                    })?;
                if arg == "--config" {
                    config = value.into();
                } else {
                    socket = Some(PathBuf::from(value));
                }
            } else {
                words.push(arg);
            }
        }
        let command = match words.as_slice() {
            [one] if one == "version" => Command::Version,
            [one] if one == "install" => Command::Install,
            [one] if one == "update" => Command::Update {
                check: false,
                version: None,
            },
            [one, two] if one == "update" && two == "--check" => Command::Update {
                check: true,
                version: None,
            },
            [one, two, version] if one == "update" && two == "--version" => Command::Update {
                check: false,
                version: Some(
                    version
                        .to_str()
                        .ok_or_else(|| {
                            io::Error::new(io::ErrorKind::InvalidInput, "version UTF-8 requise")
                        })?
                        .to_owned(),
                ),
            },
            [one] if one == "uninstall" => Command::Uninstall(false),
            [one, two] if one == "uninstall" && two == "--purge" => Command::Uninstall(true),
            [] => Command::Serve,
            [one] if one == "serve" => Command::Serve,
            [one] if one == "reload" => Command::Reload,
            [one] if one == "stats" => Command::Stats,
            [one, two] if one == "metrics" && two == "enable" => Command::MetricsEnable,
            [one, two] if one == "metrics" && two == "disable" => Command::MetricsDisable,
            [one, two] if one == "metrics" && two == "status" => Command::MetricsStatus,
            [one, two] if one == "metrics" && two == "export" => Command::MetricsExport,
            [one] if one == "health" => Command::Health(false),
            [one, two] if one == "health" && two == "--upstream" => Command::Health(true),
            [one, two] if one == "cache" && two == "clear" => Command::ClearCache,
            [one, two] if one == "cache" && two == "status" => Command::CacheStatus,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "commande inconnue ; consulter light-dns --help",
                ));
            }
        };
        if format != Format::Auto && !matches!(command, Command::Stats | Command::CacheStatus) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--format est réservé à stats et cache status",
            ));
        }
        let socket = match socket {
            Some(path) => path,
            None if matches!(
                command,
                Command::Health(_)
                    | Command::Stats
                    | Command::MetricsEnable
                    | Command::MetricsDisable
                    | Command::MetricsStatus
                    | Command::MetricsExport
                    | Command::Reload
                    | Command::ClearCache
                    | Command::CacheStatus
            ) =>
            {
                administration_socket(
                    std::path::Path::new("light-dns.sock"),
                    std::path::Path::new("/run/light-dns/control.sock"),
                )?
            }
            None => PathBuf::from("light-dns.sock"),
        };
        Ok(Self {
            config,
            socket,
            command,
            format,
            no_color,
        })
    }
}

// Select once before connecting: an unavailable local instance must never redirect
// an administrative command (especially reload/cache clear) to another daemon.
fn administration_socket(
    local: &std::path::Path,
    service: &std::path::Path,
) -> io::Result<PathBuf> {
    fn present(path: &std::path::Path) -> io::Result<bool> {
        match std::fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
    if present(local)? || !present(service)? {
        Ok(local.to_owned())
    } else {
        Ok(service.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::Path,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "light-dns-cli-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn output_options_are_validated_without_loading_configuration() -> io::Result<()> {
        for words in [
            vec!["stats", "--format", "table", "--no-color"],
            vec!["--format", "toml", "cache", "status"],
        ] {
            let args = Arguments::parse(words.into_iter().map(OsString::from))?;
            assert!(args.format != Format::Auto);
        }
        for words in [
            vec!["stats", "--format"],
            vec!["stats", "--format", "json"],
            vec!["reload", "--format", "table"],
            vec!["serve", "--format", "toml"],
        ] {
            assert!(Arguments::parse(words.into_iter().map(OsString::from)).is_err());
        }
        assert!(
            Arguments::parse(["--help", "--no-color"].into_iter().map(OsString::from))?.no_color
        );
        Ok(())
    }

    #[test]
    fn selects_local_then_service_and_retains_local_default_when_absent() -> io::Result<()> {
        let directory = Directory::new()?;
        let local = directory.0.join("light-dns.sock");
        let service = directory.0.join("control.sock");
        assert_eq!(administration_socket(&local, &service)?, local);
        fs::write(&service, "fixture")?;
        assert_eq!(administration_socket(&local, &service)?, service);
        fs::write(&local, "invalid local socket must still win")?;
        assert_eq!(administration_socket(&local, &service)?, local);
        // A lookup error must not redirect a destructive administrative command.
        assert!(administration_socket(&local.join("child"), &service).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn stale_socket_or_dangling_symlink_never_redirects_to_service() -> io::Result<()> {
        use std::os::unix::{fs::symlink, net::UnixListener};
        let directory = Directory::new()?;
        let local = directory.0.join("light-dns.sock");
        let service = directory.0.join("control.sock");
        let _service = UnixListener::bind(&service)?;
        drop(UnixListener::bind(&local)?);
        assert_eq!(administration_socket(&local, &service)?, local);
        fs::remove_file(&local)?;
        symlink(directory.0.join("missing"), &local)?;
        assert_eq!(administration_socket(&local, &service)?, local);
        Ok(())
    }

    #[test]
    fn explicit_socket_always_wins_and_serve_keeps_its_default() -> io::Result<()> {
        for words in [
            vec!["health"],
            vec!["health", "--upstream"],
            vec!["stats"],
            vec!["reload"],
            vec!["cache", "clear"],
            vec!["cache", "status"],
            vec!["metrics", "enable"],
            vec!["metrics", "disable"],
            vec!["metrics", "status"],
            vec!["metrics", "export"],
            vec!["serve"],
        ] {
            let mut words = words;
            words.extend(["--socket", "chosen.sock"]);
            let args = Arguments::parse(words.into_iter().map(OsString::from))?;
            assert_eq!(args.socket, Path::new("chosen.sock"));
        }
        for words in [vec![], vec!["serve"]] {
            let args = Arguments::parse(words.into_iter().map(OsString::from))?;
            assert_eq!(args.socket, Path::new("light-dns.sock"));
        }
        Ok(())
    }
}
