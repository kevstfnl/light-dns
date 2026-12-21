# light-dns v0.2.0-beta.5

Préversion de sécurité avec suivi local des mesures de production.

- **Répertoires du service** : correction d’une course pendant `install`/`update` qui pouvait permettre à un compte `light-dns` compromis de faire modifier les permissions d’une cible privilégiée. Ouvertures par descripteurs sans suivi de liens symboliques, puis changements de propriétaire et permissions sur les descripteurs ouverts.
- **Filtrage CNAME** : les cibles liées à la question sont contrôlées pour le type DNS demandé (A, AAAA, etc.) et pour CNAME, sur réponses fraîches comme en cache. Cela ferme le contournement des règles `$dnstype` via un alias.
- **Téléchargement des listes** : toutes les redirections HTTP(S) sont refusées avant de contacter leur destination ; les corps 3xx sont également rejetés. Une source compromise ne peut plus imposer une autre destination par redirection.
- **Mesures de production** : nouvelles commandes `metrics enable`, `metrics disable`, `metrics status` et `metrics export`. CPU, mémoire et compteurs DNS/upstream sont échantillonnés environ toutes les cinq secondes ; les 720 derniers échantillons restent en mémoire et s’exportent en CSV. Aucun nom DNS ni chronométrage par requête ; collecte désactivée au démarrage.
- **Dépendances** : mises à jour incluant `serde_json` 1.0.157 et `url` 2.5.9 pour les avis RustSec identifiés, Hickory 0.26.4 et Tokio 1.55.0. Ajout des API sûres de `rustix` sur Unix ; interdiction du code `unsafe` conservée.
- **Fiabilité et packaging** : tests UID/GID et fixtures HTTP renforcés, microbenchmark CNAME reproductible avec export CSV, et correction des fichiers manquants dans le contexte du build Docker. Runtime Docker non privilégié conservé.

## Mise à jour

Depuis une version bêta précédente, lancer en root :

```sh
light-dns update
light-dns health
light-dns stats
light-dns cache status
```

Les listes doivent désormais utiliser leur **URL finale**, même si leur ancienne
redirection restait sur le même hôte. Vérifier la destination, modifier le TOML
puis lancer `light-dns reload`. Un téléchargement refusé conserve la dernière
liste valide ; sans cache, les autres filtres et le service DNS restent actifs.
Les sources internes configurées directement restent autorisées : ce correctif
ne constitue pas un filtrage général des sorties réseau.

Pour collecter puis exporter les mesures :

```sh
light-dns metrics enable
light-dns metrics status
light-dns metrics disable
light-dns metrics export > metrics.csv
```

L’arrêt conserve l’historique ; une réactivation le vide. Un reload conserve la
collecte, mais un redémarrage la désactive et perd l’historique. Voir le
[guide des mesures](https://github.com/kevstfnl/light-dns/blob/v0.2.0-beta.5/docs/utilisation.md#mesures-continues-en-production).

## Validation et limites

Les validations locales AMD64 couvrent UDP/TCP, IPv4/IPv6, cache, reload,
régressions de sécurité, collecte et conteneur non privilégié. Le workflow
vérifie aussi OpenRC sur Alpine AMD64 avant publication et construit le binaire
AArch64 sans l’exécuter. Cette préversion ne revendique aucune validation
Alpine AArch64 ou Raspberry Pi physique ; celle-ci reste réservée au mainteneur.

Le microbenchmark synthétique mesure environ 1,35–1,37 µs p50 pour un contrôle
CNAME autorisé d’un lien, et 28,3 µs pour 16 liens. Le double contrôle entraîne
un surcoût mesuré ; ces chiffres ne représentent pas la latence DNS de bout en
bout. Protocole et résultats détaillés dans le
[guide de maintenance](https://github.com/kevstfnl/light-dns/blob/v0.2.0-beta.5/docs/maintenance.md#mesures-reproductibles).
