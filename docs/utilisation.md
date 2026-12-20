# Configuration et administration

## Configuration minimale

```toml
[dns]
listen = "127.0.0.1:1053"
upstreams = ["1.1.1.1:53", "9.9.9.9:53"]

[rewrites]
"router.home.arpa" = "192.168.1.1"
"*.home.arpa" = "192.168.1.10"

[filtering]
enabled = true
cache_dir = "data/filters"
```

Le cache DNS est actif par défaut. Le filtrage télécharge par défaut les listes AdGuard DNS et Peter Lowe ; ajouter `sources = []` dans `[filtering]` pour utiliser seulement ses fichiers locaux. Au premier démarrage sans cache disque, les listes distantes deviennent actives après leur téléchargement. Le dossier `data/filters` est relatif au répertoire de lancement ; en Docker, utiliser le chemin `/var/lib/light-dns/filters` de l’exemple fourni.

Les rewrites exacts sont prioritaires. Un wildcard réserve sa zone locale sans forwarding, même en cas de panne des upstreams ; il ne fournit pas d’adresse à son apex. Les réécritures des listes distantes sont interdites par défaut ; `allow_dnsrewrite = true` accorde cette confiance explicitement à une source HTTPS.

Les URL des listes doivent désigner leur destination finale : les redirections
HTTP(S) sont refusées, même vers le même hôte. Une réponse 3xx conserve la dernière
liste valide ; sans cache, les autres filtres et le service DNS restent actifs.
Pour migrer une source qui redirige, vérifier sa destination puis modifier son URL
dans le TOML et lancer explicitement `reload`. Les sources HTTP(S) internes
configurées directement restent autorisées ; ce contrôle n'est pas une restriction
générale des destinations réseau ni une protection contre le rebinding DNS.

Dans une réponse upstream ou en cache, chaque cible de la chaîne CNAME liée à la
question est contrôlée pour le type demandé (A, AAAA, etc.) ainsi que pour CNAME.
Les exceptions et priorités restent évaluées dans chaque contexte ; une exception
explicite sur le nom interrogé conserve son effet sur la chaîne.

## Administration

Depuis v0.2.0-beta.3, la CLI sélectionne la socket ainsi : `--socket` explicite, sinon `light-dns.sock` dans le dossier courant si présente, sinon `/run/light-dns/control.sock` si présente. Sans socket présente, le chemin local reste le défaut. Une erreur sur la socket choisie ne provoque aucun essai sur une autre instance.

Ainsi, `light-dns health`, `stats`, `reload` et `cache clear` trouvent automatiquement le service OpenRC. Les versions antérieures exigent encore `--socket`.

Pour un chemin personnalisé, préciser le chemin choisi au démarrage avec `--socket` :

```bash
light-dns --socket "$HOME/.local/state/light-dns/control.sock" stats
light-dns --socket "$HOME/.local/state/light-dns/control.sock" reload
light-dns --socket "$HOME/.local/state/light-dns/control.sock" cache clear
light-dns --socket "$HOME/.local/state/light-dns/control.sock" health
light-dns --socket "$HOME/.local/state/light-dns/control.sock" health --upstream
```

Dans Compose, utiliser la socket par défaut du conteneur : par exemple `docker compose exec light-dns light-dns stats`, ou remplacer `stats` par les autres commandes ci-dessus, sans l’option `--socket` native.

`stats` et `cache status` affichent des tableaux en terminal, et du TOML lorsque la sortie est redirigée ; `health` vérifie le contrôle et le DNS local UDP/TCP, et `--upstream` ajoute une résolution externe. Un échec renvoie un code non nul. Seuls l’utilisateur du service et root peuvent administrer la socket.

Sans options, le serveur utilise `config.toml` et `light-dns.sock` dans le répertoire courant. Les commandes administratives utilisent uniquement la socket. `reload` relit le TOML du serveur, vide le cache DNS en cas de succès et conserve l’état actif en cas d’erreur. Un changement d’écoute exige un redémarrage ; aucune surveillance automatique du TOML n’est effectuée.

Pour les chemins et commandes du service OpenRC, consulter le [guide Alpine](alpine.md). Pour les volumes et le réseau Compose, consulter le [guide Docker](docker.md).

## État du cache

```sh
light-dns cache status
light-dns cache clear
```

`cache status` fournit les champs TOML suivants (ou leur présentation en tableau) : `enabled`, `entries`, `max_entries`, `estimated_bytes`, `max_memory_bytes`, `max_ttl_secs`, `hits` et `clears`. Les nombres d’entrées et la taille sont indicatifs après maintenance interne du cache. La mémoire pondérée n’est pas la RAM totale du processus. Hits et vidages sont cumulés depuis le démarrage, y compris après un reload ou un vidage ; aucun TTL ni contenu n’est modifié par cette lecture.

La socket est sélectionnée comme pour `stats` ; `--socket CHEMIN` reste prioritaire. Sous Docker : `docker compose exec light-dns light-dns cache status`. Disponible depuis v0.2.0-beta.3.

## Mesures continues en production

```sh
light-dns metrics enable
light-dns metrics status
light-dns metrics export > metrics.csv
light-dns metrics disable
light-dns metrics export > metrics-final.csv
```

La collecte est désactivée au démarrage. `enable` prend un premier échantillon
puis poursuit environ toutes les cinq secondes ; cette période s'ajoute au temps
de lecture des mesures. Les 720 derniers échantillons restent en mémoire, soit
environ une heure. Les plus anciens sont remplacés. Aucune écriture disque n'est
effectuée par le serveur ; les redirections des exemples créent les fichiers
CSV sur la machine du client CLI. Aucun nom DNS ni adresse client n'est collecté.

`disable` arrête les nouveaux échantillons et conserve l'historique pour export.
Une nouvelle activation après arrêt commence une fenêtre vide. Répéter `enable`
pendant une collecte active conserve la fenêtre. Un `reload` conserve la collecte
et son historique ; un redémarrage du démon les perd et désactive la collecte.
Les compteurs DNS restent cumulés depuis le démarrage, même après réactivation.

`status` retourne du TOML : activation, période nominale, capacité, nombre
d'échantillons, erreurs de mesure et échantillons évincés. `export` retourne
toujours du CSV brut, même en terminal ; les deux commandes n'utilisent pas
`--format`. L'export est possible pendant la collecte et reflète un instantané
de la fenêtre. Il est borné à 512 Kio et utilise la même socket privée que les
autres commandes administratives. Pour viser explicitement OpenRC, ajouter
`--socket /run/light-dns/control.sock` ; sous Docker, utiliser par exemple
`docker compose exec -T light-dns light-dns metrics export > metrics.csv`.

Le CSV contient l'horodatage Unix en millisecondes, le temps monotone depuis
l'activation (`elapsed_ms`), le PID, le CPU cumulé du processus en nanosecondes,
RSS/pic RSS en octets, les threads, les compteurs DNS/upstream et l'état du cache.
CPU et mémoire nécessitent Linux et `/proc`. Les valeurs indisponibles sont des
cellules vides, jamais des zéros inventés ; `measurement_error = 1` signale un
échantillon incomplet. Une collecte expirée après deux secondes augmente le
compteur d'erreurs sans ajouter de ligne. Ces lectures ne sont pas atomiques ;
la résolution du CPU dépend des ticks du noyau malgré la conversion en nanosecondes.

Entre deux lignes d'une même activation, calculer le débit avec
`1000 × Δrequests / Δelapsed_ms`, et l'utilisation CPU avec
`100 × Δcpu_total_ns / (1 000 000 × Δelapsed_ms)` : 100 % représente un cœur,
plus de 100 % est possible avec plusieurs threads. Ne pas mélanger des sessions
ou PID différents et exclure les champs manquants ou intervalles nuls.
Cette collecte lit les compteurs existants et `/proc` hors du chemin des
requêtes ; elle ne mesure pas leur latence p50/p95/p99. Son propre coût fait
partie du CPU du processus. Les latences CNAME sont mesurées séparément par le
[harnais de maintenance](maintenance.md#mesures-reproductibles).

## Affichage et diagnostic

Les titres sont colorés en terminal, les succès en vert et les points à vérifier
en jaune. Les erreurs de commande apparaissent en rouge
sur stderr. Les couleurs sont désactivées si la sortie n’est pas un terminal,
si `TERM=dumb`, ou avec `--no-color`/`NO_COLOR` (même vide). Les logs du serveur
conservent leur format sans couleur.

```sh
light-dns stats                         # tableau en terminal
light-dns cache status --format table   # tableau même dans une redirection
light-dns stats --format toml > stats.toml
light-dns --no-color stats
NO_COLOR=1 light-dns health
```

`--format auto` est le défaut ; `table` et `toml` sont réservés à `stats` et
`cache status`. Le format TOML n’ajoute ni décoration ni code ANSI. Les champs
existants et le protocole de contrôle `OK`/`ERR` sont conservés. Un ancien serveur
reste administrable ; les nouveaux champs absents sont marqués indisponibles
par l’affichage humain. Une erreur garde un code de sortie non nul.

`stats` regroupe les compteurs DNS, les échecs/évitements/sondes upstream, les
règles actives et l’occupation du cache. Il affiche la durée de fonctionnement,
la part des requêtes bloquées, la part servie depuis le cache par rapport à
**toutes les requêtes reçues**, et le débit moyen depuis le démarrage. Ce débit
n’est pas une mesure instantanée ; le pourcentage cache ne mesure pas seulement
les requêtes admissibles au cache. Sans dénominateur, le résultat est indisponible.

Le nouveau tableau TOML `[process]` contient `pid`, `version`, `os`, `arch`, et,
sous Linux quand `/proc/self/status` est lisible, `rss_bytes`, `peak_rss_bytes`,
`data_bytes`, `threads` et `cpu_total_ns` (CPU cumulé utilisateur + système).
Il décrit le **serveur interrogé**, pas le client CLI.
Les champs mémoire sont en octets ; le tableau humain présente aussi Kio/Mio/Gio.
La lecture est effectuée lors de `stats` ou par la collecte `metrics` explicitement
activée, sans travail supplémentaire pour les requêtes DNS. Les mesures absentes sont
omises du TOML et `measurement_error` explique une collecte indisponible ou
incomplète ; elles ne sont jamais remplacées par zéro.

Pour diagnostiquer une hausse mémoire, comparer RSS actuelle, pic RSS et poids
estimé du cache sur plusieurs relevés. VmData est la taille des données virtuelles,
**pas la RAM résidente** ; le pic RSS est cumulé depuis le démarrage. Le budget
Moka ne plafonne pas la mémoire totale du processus. Voir aussi le
[protocole de mesure du filtrage](filter-memory.md).

Les avertissements d’erreurs DNS/upstream portent sur des compteurs cumulés :
ils ne prouvent pas une panne actuelle. Vérifier `health`, puis `health --upstream`
et les journaux du service. Zéro règle peut correspondre à un filtrage désactivé
ou à des listes en attente. Un cache proche de 90 % de son budget est signalé,
en précisant que les évictions à la limite sont normales. Un cache activé avec
une capacité ou un TTL nul est signalé comme ne conservant aucune réponse.

Ces informations n’entraînent aucun téléchargement, rechargement de TOML ou
changement de configuration. Seul `health --upstream` ajoute explicitement le
contrôle de résolution externe déjà prévu par cette commande.
