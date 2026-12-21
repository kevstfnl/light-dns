# Maintenance

## Vérifications

Lire les [règles de contribution](../AGENTS.md). Conserver les fixtures réseau locales, les interdictions d’`unsafe`, la CLI et le format TOML.

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo check --locked
cargo build --release --locked
```

Les tests de configuration valident les TOML natif, Docker et Alpine, ainsi que l’exemple du [guide de configuration](utilisation.md). Les tests réseau exigent des sockets UDP/TCP loopback, IPv6 et Unix autorisées. `EPERM` est un échec d’environnement, pas une validation ; ne pas l’ignorer ni contourner les restrictions.

Test explicite du conteneur, sur Linux AMD64 uniquement :

```bash
docker compose config --quiet
docker build --platform linux/amd64 --tag light-dns:validation .
cargo test --locked --test integration deployment::docker -- --ignored --nocapture
```

Ce test crée ses propres ressources temporaires. Ne pas le lancer contre des ressources de production. Le healthcheck Compose local n’exige pas Internet ; l’état `unhealthy` ne redémarre pas à lui seul le conteneur.

La collecte de production est décrite dans le [guide des mesures continues](utilisation.md#mesures-continues-en-production) : activation/désactivation par CLI, fenêtre mémoire de 720 échantillons, export CSV local. Elle conserve les compteurs existants et ne mesure aucune latence individuelle des requêtes.

## Mesures reproductibles

Linux avec `/proc` et `getconf`. Construire les binaires avant de mesurer, sans build ni campagne concurrente. Les résultats restent sous `target/benchmarks/` : copier ce dossier avant un `cargo clean` pour les archiver.

Pour mesurer spécifiquement le surcoût des CNAME autorisés :

```sh
cargo test --release --locked --lib cname_allowed_costs --no-run
LIGHT_DNS_OFFLINE_DIR=target/benchmarks/cname cargo test --release --locked --lib cname_allowed_costs -- --ignored --nocapture --test-threads=1
```

Le CSV `cname-allowed.csv` compare cinq paires alternées sur 1000 masques,
pour A/AAAA et des chaînes de 1/16 liens. `typed_and_cname` est le contrôle actuel ;
`cname_only_reference` isole l'ancien contrôle CNAME seul sur des données permises.
Cette référence reste uniquement dans le harnais : elle ne doit pas servir à
désactiver le correctif. Chaque mesure réchauffe le moteur ; elle ne consulte pas
un cache DNS réseau. Les p50/p95/p99 concernent les 1000 dernières opérations de
chaque essai de 250 ms minimum, et non une latence DNS de bout en bout. Le CPU est
estimé par les ticks `/proc` ; RSS et pic RSS concernent tout le processus. Aucun
gain ni régression globale en production ne se déduit de ce seul microbenchmark.

Résultat local du 2026-12-21 : Linux x86_64, Rust 1.99.1, profil release,
base `a2a4282` avec les modifications locales de cette branche. Aucun autre
build/test de cette campagne n’était lancé pendant les mesures. Les valeurs
ci-dessous sont les médianes des cinq essais, en microsecondes par contrôle.

| Cas autorisé | p50 référence CNAME seule | p50 actuel | p95 actuel | p99 actuel | CPU actuel estimé |
| --- | ---: | ---: | ---: | ---: | ---: |
| A, 1 lien | 0,710 | 1,350 | 1,400 | 1,440 | 1,397 |
| AAAA, 1 lien | 0,710 | 1,370 | 1,420 | 1,450 | 1,397 |
| A, 16 liens | 17,420 | 28,340 | 29,060 | 30,210 | 27,778 |
| AAAA, 16 liens | 17,400 | 28,320 | 29,029 | 30,640 | 28,889 |

Sur ce corpus, le p50 augmente de 90–93 % pour un lien, et d’environ 63 % pour
16 liens. Le surcoût absolu est de 0,64–0,66 µs et 10,9 µs respectivement.
La RSS du processus est restée à 19684 Kio pendant ces mesures ; cela ne
constitue pas une mesure isolée de la mémoire par requête. Le double contrôle
de sécurité est conservé. Aucune mesure ARM64/Raspberry Pi ni de latence réseau
complète n’est déduite de ces résultats.

```bash
cargo build --release --locked
cargo test --release --locked --lib --no-run
# Microbenchmarks Rust ignorés par défaut ; candidats uniquement dans les tests.
LIGHT_DNS_OFFLINE_DIR="$PWD/target/benchmarks/offline" cargo test --release --locked --lib offline:: -- --ignored --nocapture --test-threads=1
# Exemple : mesurer chaque variante cache dans un processus distinct.
LIGHT_DNS_OFFLINE_DIR="$PWD/target/benchmarks/cache-current" LIGHT_DNS_CACHE_VARIANT=current cargo test --release --locked --lib dns::cache::offline::cache_storage -- --ignored --nocapture --test-threads=1
LIGHT_DNS_OFFLINE_DIR="$PWD/target/benchmarks/cache-parsed" LIGHT_DNS_CACHE_VARIANT=parsed cargo test --release --locked --lib dns::cache::offline::cache_storage -- --ignored --nocapture --test-threads=1
```

Ces commandes produisent les CSV des harnais Rust ; elles ne remplacent pas l'ancienne orchestration Python : aucun manifeste, agrégat ni alternance de processus n'est généré automatiquement. Pour une campagne A/B, archiver le commit, l'état Git, le lockfile, les empreintes des sources/binaires et les versions des outils ; lancer cinq paires dans des dossiers distincts en alternant leur ordre. Ces expériences ne modifient pas le serveur. La borne EDNS ne couvre que A/AAAA/CNAME/SOA et garde la pré-sérialisation pour tout autre cas. Le cache pré-parsé conserve un message immuable, le clone au hit et vieillit les TTL ; son poids expérimental ne sait estimer que les fixtures A/SOA.

Les microbenchmarks incluent le coût du chronomètre et du harnais : p50/p95/p99 portent sur les 1000 dernières opérations, CPU et débit sur toutes les opérations pendant au moins 250 ms. Une opération cache concurrente est un lot de 32 ou 256 lectures, y compris les tâches Tokio, pas une latence DNS individuelle. Le CSV indique le nombre d’opérations ; multiplier par la taille du lot pour compter les lectures. Les expériences de conversion ASCII, de scratch `PatternSet` et de filtrage des identifiants en place isolent ces seuls coûts, pas un changement complet du moteur. Aucun compteur d’allocations n’est fourni.

La RSS des A/B cache dans un processus contient les deux variantes ; comparer plutôt les campagnes séparées. Les caches remplis partagent le budget configuré, mais peuvent retenir des nombres d’entrées différents : lire aussi les compteurs de capacité. VmHWM inclut les phases précédentes ; ne pas attribuer un pic global à une seule opération.

Campagnes DNS (loopback synthétique, pas le réseau réel) :

```bash
cargo test --release --locked --test integration performance::dns_cache -- --ignored --nocapture --test-threads=1
cargo test --release --locked --test integration performance::filtering::dns_filtering -- --ignored --nocapture --test-threads=1
cargo test --release --locked --test integration performance::forwarding::dns_forwarding -- --ignored --nocapture --test-threads=1
cargo test --release --locked --lib filtering::memory::filtering_memory -- --ignored --nocapture --test-threads=1
```

Le premier inclut client et upstream dans le processus mesuré ; les deux suivants isolent le démon. Filtrage : domaines simples/avancés, exceptions, rewrites, cache, CNAME, puis A/AAAA/NXDOMAIN avec EDNS, réponse près de 512 octets, troncature et TCP complet. Le filtrage accepte 1/4/32/256 clients (défaut : 1/32/256) et le forwarding de 1 à 256 ; `LIGHT_DNS_BENCH_CONCURRENCY=1,4` réduit explicitement la campagne. `LIGHT_DNS_BENCH_SCENARIOS=advanced_hit,advanced_miss` isole des scénarios de filtrage nommés dans le CSV, sans modifier la campagne complète par défaut ; un nom inconnu est une erreur. Le filtrage réalise 50000 tentatives par cas et cinq essais ; le forwarding utilise 2 s d’échauffement et 10 s de charge par essai.

`LIGHT_DNS_BENCH_BINARY` et `LIGHT_DNS_BENCH_COMPARE_BINARY` sélectionnent deux binaires existants avec alternance ; `LIGHT_DNS_BENCH_CSV` choisit le CSV. Employer des chemins absolus. Les noms des variantes sont `current/before` pour le filtrage et `before/candidate` pour le forwarding. Les CSV séparent succès, erreurs et timeouts ; un fichier `*.error.txt` marque une campagne incomplète. Les percentiles ne portent que sur les succès ; le CPU par succès inclut le travail des échecs. Les mesures en boucle fermée ne reproduisent pas un trafic à débit d’arrivée imposé.

Le forwarding distingue la première bascule (`cold_failover_us`) du régime établi qui inclut les sondes. `LIGHT_DNS_BENCH_TIMEOUT_MS` change le timeout de sa fixture (défaut historique 100 ms). Comparer séparément 500, 750, 1000 et 2000 ms, en identifiant chaque CSV par ce paramètre. Les tests fonctionnels couvrent la reprise ; une mesure de reprise sous congestion réelle reste nécessaire.

Le défaut de production reste 2000 ms par upstream, UDP et fallback TCP compris. Un timeout plus court réduit l’attente de première panne mais augmente le risque d’exclure un upstream sain sur réseau congestionné. Les upstreams sont essayés séquentiellement ; l’exclusion dure 5 s par transport et les sondes partagent les ressources bornées. Ne pas déduire un timeout de production d’un upstream factice rapide.

Pour la mémoire du filtrage, le harnais mesure aussi les recherches répétées/variées et concurrentes : `LIGHT_DNS_MEMORY_DOMAINS=450000`, `LIGHT_DNS_MEMORY_MASKS=1000`, `LIGHT_DNS_MEMORY_QUERIES=100000`, `LIGHT_DNS_MEMORY_WORKERS=4`, `LIGHT_DNS_MEMORY_CSV=chemin.csv`, ou `LIGHT_DNS_MEMORY_FILE=/corpus/fige.txt` sélectionnent la charge et le corpus. Conserver son SHA-256. Le pic de reload peut comprendre deux index et les structures de compilation ; le budget Moka n’est pas un plafond de RSS. Voir le [diagnostic PikeVM et le protocole Raspberry Pi](filter-memory.md), dont le harnais séparé de mesure des caches regex.

Conserver une optimisation seulement si le gain dépasse la dispersion des références et atteint 5 % dans quatre paires sur cinq, sans hausse répétée supérieure à 5 % des autres indicateurs ni erreur supplémentaire. Comparer CPU, p95/p99, débit réussi et mémoire. Sans campagne DNS autorisée, laisser le candidat hors du code de production et classer le résultat non concluant.

## Invariants à préserver

- Le serveur réserve OPT en cas de troncature UDP ; respecter la taille EDNS du client plafonnée à 1232, TC, les flags DNSSEC et le retour TCP complet. Ne jamais supprimer la pré-sérialisation sans borne sûre et mesures.
- Le cache sépare les contextes DNS pertinents, ne prolonge pas les TTL et rejette notamment les réponses partielles/signées non prises en charge. Les négatifs nécessitent un SOA de zone cohérent. Rewrites et filtres précèdent les hits ; purge/reload remplacent la génération pour empêcher un repeuplement tardif.
- Les rewrites exacts priment ; seuls les wildcards du closest encloser synthétisent une adresse. Un nom existant plus précis bloque un wildcard plus haut. Les zones wildcard, apex compris, ne sont jamais forwardées ; un type absent produit NODATA.
- Les formats domaines/hosts couvrent les descendants ; les modificateurs inconnus font ignorer toute la règle. Les exceptions prioritaires et l’allowlist utilisateur restent actives. Les exceptions `$dnsrewrite` concernent seulement les rewrites ; `$badfilter` compare l’identité complète de règle.
- Les rewrites TOML priment sur les listes. Les réécritures de listes restantes privilégient code/réponse vide, puis CNAME, puis union des RR ; l’ordre source/ligne départage les conflits. Les CNAME liés à la question sont contrôlés pour le type demandé et pour CNAME, aussi au cache ; cycles et chaînes de plus de 16 liens sont refusés.
- Les fichiers locaux configurés sont de confiance pour `$dnsrewrite`. Les sources distantes l’interdisent par défaut, cache disque compris : une règle interdite est ignorée en entier, jamais convertie en blocage. `allow_dnsrewrite = true` exige HTTPS. Toutes les redirections de listes sont refusées avant de contacter leur destination ; leurs corps sont rejetés, même s’ils contiennent des règles valides. Configurer l’URL finale. Retirer l’autorisation puis recharger la révoque hors ligne.
- Une erreur de téléchargement/compilation conserve le dernier index valide. Les fichiers distants sont privés (`0600`), liés à l’URL et remplacés atomiquement ; une sauvegarde échouée est réessayée. Ce mécanisme ne garantit pas la durabilité après coupure électrique. Nettoyer les temporaires abandonnés uniquement service arrêté.
- Le répertoire de contrôle est privé ; socket et verrou sont `0600`. Le verrou compagnon reste sur disque et ne doit pas être supprimé pendant le service. La récupération après crash préserve les chemins étrangers et les sockets actives. `SIGINT`/`SIGTERM` arrêtent proprement le service.
- La gestion privilégiée prépare les répertoires du service composant par composant sans suivre les liens symboliques, puis applique propriétaire et permissions sur les descripteurs ouverts. Un remplacement de chemin après le précontrôle ne doit jamais modifier une cible extérieure. Les fixtures AMD64 vérifient les opérations réelles sur leurs propres UID/GID, sans compte système ni privilèges root.

## Forgejo

`.forgejo/workflows/ci.yml` conserve la CI et la publication Docker Forgejo. Le runner `FORGEJO_CI_RUNNER` (défaut `ubuntu-latest`) doit être Linux AMD64 avec Git, Bash, Node.js 24, rustup, compilateur C, make, CMake, jq, tar, sha256sum, GNU install et CA ; le label ne provisionne pas cet environnement. Activer le service de cache du runner si utilisé.

La publication reste manuelle, sur une révision de confiance, avec `image_tag`. Le runner `FORGEJO_DOCKER_RUNNER` (défaut `docker-amd64`) exige Docker Linux AMD64 ; utiliser un moteur dédié. Configurer `FORGEJO_REGISTRY_USER` et le secret `FORGEJO_REGISTRY_TOKEN` limité à l’écriture des packages. Les PR n’ont pas besoin de ces secrets ni du moteur Docker.

L’image publiée est `<hôte-forgejo>/<propriétaire>/<dépôt>:<image_tag>` en minuscules ; un tag peut être remplacé. Pour la déployer, définir `LIGHT_DNS_IMAGE` dans `.env`, s’authentifier si nécessaire avec un compte de lecture, puis `docker compose pull` et `docker compose up -d --no-build`.

## Releases GitHub Alpine ARM64

`.github/workflows/release.yml` vérifie fmt, Clippy, les tests Rust, check avec lockfile et les scripts shell sur Linux AMD64. Il construit les binaires musl AArch64 et AMD64, puis vérifie OpenRC dans Alpine AMD64 : exécution non-root, capacité minimale, santé UDP/TCP, administration sans `--socket`, état et vidage du cache, reload et arrêt. Aucun binaire ARM n’est exécuté.

Les PR et pushes sur `main` ne créent aucune release : `check` et `build` peuvent être verts alors que `publish` est marqué `skipped`. Le résumé du build sur `main` rappelle désormais cette distinction. Une hausse de version Cargo sans nouveau tag ne publie rien. Un tag `vX.Y.Z` ou préversion correspondant à Cargo déclenche la publication après ces contrôles. Le job final crée un brouillon, vérifie les sommes, charge les cinq assets puis publie ; les préversions sont marquées prerelease. Une release publiée n’est jamais remplacée. `workflow_dispatch` permet de reprendre un tag existant dont la release n’est pas encore publiée.

Les actions sont figées par SHA. Outils : Rust 1.99.1, cargo-zigbuild 0.23.4, Zig 0.15.2, CMake 4.4.5 et ShellCheck 0.11.0. Les archives d’outils sont vérifiées par SHA-256. Le job de publication utilise l’API REST avec le jeton GitHub intégré et `contents: write` ; aucune GitHub CLI n’est nécessaire.

Reproduction depuis Linux AMD64 avec les outils Rust, C/make, Git, jq, curl, tar, xz et binutils :

```sh
rustup toolchain install 1.99.1 --profile minimal --target aarch64-unknown-linux-musl,x86_64-unknown-linux-musl
sh scripts/setup-release-tools.sh "$PWD/target/release-tools"
export PATH="$PWD/target/release-tools/cargo-zigbuild:$PWD/target/release-tools/zig:$PWD/target/release-tools/cmake/bin:$PATH"
RUSTUP_TOOLCHAIN=1.99.1 RUSTFLAGS=-Dwarnings cargo zigbuild --release --locked --target aarch64-unknown-linux-musl --target x86_64-unknown-linux-musl
cargo test --locked --test integration alpine_openrc -- --ignored
sh scripts/package-release.sh v0.2.0-beta.5
cargo test --locked --test integration packaging::
shellcheck packaging/alpine/bootstrap.sh packaging/alpine/install.sh scripts/setup-release-tools.sh scripts/package-release.sh
sh -n packaging/alpine/light-dns.initd
actionlint .github/workflows/release.yml
```

Mettre à jour Cargo, son lockfile, la version du bootstrap et les exemples ensemble. Committer les fichiers validés avant d’empaqueter : `REVISION` identifie HEAD. Les assets et `SHA256SUMS` sont produits dans `target/release-assets/`. Les notes viennent de `docs/release-notes.md`. Après publication, vérifier les téléchargements anonymes et les sommes, puis la sélection de la nouvelle version par `update --check`. Consigner les résultats dans `TODO.MD`.

Le tag doit pointer vers le commit contenant la nouvelle version Cargo, le lockfile, le bootstrap et les notes synchronisés. Un lancement manuel sur un ancien tag construit le code de cet ancien tag, pas le dernier `main` ; il ne sert pas à publier de nouveaux correctifs sous une version déjà publiée. Un tag publié ne doit pas être déplacé : utiliser un nouveau numéro pour tout correctif. Zig peut signaler `ignoring deprecated linker optimization setting '1'` à l’édition de liens ; cet avertissement reste visible, et Clippy doit rester sans avertissement.

La compilation croisée et les essais AMD64 ne remplacent pas les validations matérielles du mainteneur sur Raspberry Pi, notamment reboot, mise à jour/rollback et purge. Voir le [guide Alpine](alpine.md).
