# Validations restantes

## Publication v0.2.0-beta.5 — 2026-12-21

- [x] Confirmer le merge de la PR #1 dans `main` (`6a0ef38`) et sa CI réussie (run 50697529195).
- [x] Synchroniser Cargo/lockfile, bootstrap et exemples de téléchargement sur beta.5 ; préparer les notes de sécurité, migration des URL finales et commandes de mesures.
- [x] Valider beta.5 localement : 53 tests unitaires et 126 tests d’intégration réussis, fmt/Clippy sans avertissement/check avec lockfile et build release AMD64 réussis. Quota disque temporaire résolu par nettoyage des anciens fichiers de compilation ; échec intermittent `AlreadyExists` d’une fixture de contrôle absent à la relance complète de l’intégration.
- [ ] Publier la préversion via un nouveau tag après validation locale et suivre tous les jobs GitHub, sans déplacer de tag existant.
- [ ] Vérifier anonymement les cinq assets, leurs SHA-256, le contenu de l’archive et la sélection de beta.5 par `update --check`.
- [ ] Validation matérielle Alpine AArch64/Raspberry Pi par le mainteneur ; aucun binaire ARM exécuté par l’agent.

## Tests et suivi de production — 2026-12-21

- [x] Tester le chemin de résolution UID/GID utilisé en production avec une commande `id` de fixture : UID/GID numériques, espaces, zéro, sortie vide/invalide, dépassement et statut d’échec ; aucune modification des comptes hôtes.
- [x] Borner à deux secondes l’attente de la tâche HTTP après le téléchargement et l’annuler explicitement en cas d’expiration.
- [x] Ajouter `metrics enable/disable/status/export` sur la socket administrative existante : collecte désactivée par défaut, période nominale de cinq secondes, 720 échantillons maximum, export CSV borné à 512 Kio sur stdout. Aucun nom DNS, fichier côté serveur ou chronométrage par requête.
- [x] Vérifier activation avant démarrage du collecteur, fenêtre bornée, valeurs manquantes, export maximal, arrêt sans publication tardive, réactivation, reload et CSV sans couleurs. Validation AMD64 : 53 tests unitaires et 126 tests d’intégration réussis, 12 ignorés par défaut ; fmt, Clippy sans avertissement et check avec lockfile réussis.
- [x] Construire `light-dns:security-metrics-validation` en release Linux AMD64 et exécuter le test Docker étendu aux commandes de mesures ; UID non-root, lecture seule et aucune capacité conservés, UDP/TCP/reload/cache/reprise/arrêt validés.
- [x] Ajouter et exécuter le microbenchmark `cname_allowed_costs` : cinq paires alternées, A/AAAA, 1/16 liens autorisés, 1000 masques, export CSV avec latences/CPU/RSS. Référence CNAME seule limitée au harnais ; aucune modification supplémentaire du filtrage de production. Protocole et résultats dans [maintenance](docs/maintenance.md#mesures-reproductibles).
- [ ] Mesurer sous la charge réelle du mainteneur et exporter la fenêtre avant redémarrage ; validation Alpine AArch64/Raspberry Pi toujours manuelle. Aucun test ARM64 ni commit/push/PR effectué par l’agent.

## Sécurité — 2026-12-21, branche `security`

- [x] Reproduire les trois alertes de `security-report.json` avant correction : cible CNAME bloquée uniquement pour A renvoyée, cible de redirection HTTP contactée, permissions d’un répertoire extérieur modifiées après substitution de `filters`.
- [x] Corriger #1 par ouvertures relatives sans suivi de liens et changements de propriétaire/permissions sur descripteurs (`rustix`) ; vérifier les substitutions après précontrôle et après ouverture, chaque composant et les objets non répertoires sur fixtures AMD64 sans root.
- [x] Corriger #3 pour le type demandé et CNAME ; vérifier A/AAAA, chaînes désordonnées, exceptions, exclusions de types, UDP/TCP, cache et mise à jour des filtres.
- [x] Corriger #2 en refusant toutes les redirections de listes et les corps 3xx ; vérifier 301/302/303/307/308, destinations relatives/IPv4/IPv6, absence de contact de la cible et conservation des listes en mémoire/disque après redémarrage.
- [x] Mettre à jour les dépendances approuvées, dont `serde_json` 1.0.157 et `url` 2.5.9. Comparaison OSV des 230 paquets du lockfile : aucun avis retourné après mise à jour (quatre avis avant correction).
- [x] Validation Rust AMD64 : 46 tests unitaires et 125 tests d’intégration réussis, 11 ignorés par défaut ; doctests, fmt, Clippy `--all-targets` sans avertissement et check `--all-targets` avec lockfile réussis. Premier passage : erreur intermittente `AlreadyExists` dans `reload_replaces_filtering_and_cache_settings`, absente lors du test isolé et de la relance complète des tests d’intégration.
- [x] Construire `light-dns:security-validation` avec le Dockerfile en Linux AMD64 et `cargo build --release --locked` ; corriger l’absence des deux fichiers Alpine embarqués dans le contexte Docker. Test Docker existant exécuté séparément avec succès : UID non-root, racine en lecture seule, aucune capacité, UDP/TCP, reload, cache persistant, crash/reprise et arrêt propre.
- [ ] Retester manuellement sur l’installation du mainteneur, notamment Alpine AArch64/Raspberry Pi ; commit/push/PR laissés au mainteneur. Aucun test ARM64 effectué ni aucune publication réalisée.

## Validations précédentes

- [x] Diagnostiquer l’absence de release après `ca36ce0` : CI GitHub 43658186492 réussie (`check`/`build`), publication ignorée car push sur `main` sans nouveau tag. Préparer v0.2.0-beta.4 (Cargo/lockfile/bootstrap/exemples/notes synchronisés) et expliciter le déclencheur dans le résumé du build. Validation locale : 163 tests réussis, 11 ignorés ; fmt, Clippy, check, build release, ShellCheck et actionlint réussis.
- [x] v0.2.0-beta.4 publiée le 2026-11-15 : tag existant et préversion publique confirmés lors de la préparation de beta.5. Aucun tag existant déplacé et aucune release publiée modifiée.

- [x] Améliorer la CLI : tableaux en terminal, couleurs désactivables, TOML conservé en redirection, diagnostics mémoire/PID/threads du serveur et avertissements sur les compteurs cumulés. Vérification en pseudo-terminal (NO_COLOR, --no-color, TERM=dumb, TOML sans ANSI) et 163 tests réussis, 11 ignorés ; fmt, Clippy, check et build release verrouillés validés. Voir [utilisation](docs/utilisation.md#affichage-et-diagnostic).

- [x] Corriger les captures inutilisées du moteur multi-motifs : repli PikeVM testé explicitement, mémoire bornée, priorités/réécritures/CNAME et libération de cinq générations sous lecteurs concurrents. Validation AMD64 : 156 tests réussis, 11 ignorés ; fmt, Clippy sans avertissement, check et build release avec lockfile.
- [x] Mesurer le correctif mémoire sur corpus synthétique AMD64 : cinq paires alternées, cache regex ramené de 2,55 Gio à 3,30 Mio ; 11 millions de requêtes DNS comparatives sans erreur, puis 5 millions sur quatre cœurs/workers fixes. Benchmarks complets EDNS/forwarding incomplets (échecs reproduits sur les deux versions) : aucune validation globale ni ARM64 déduite.
- [ ] Confirmer le correctif mémoire sur les listes exactes de l’incident et sur Alpine ARM64/Raspberry Pi 5 avec le mainteneur : voir [protocole et mesures](docs/filter-memory.md).

- [x] Réexécuter les tests AMD64 avec fixtures UDP/TCP, IPv4/IPv6 et Unix dans un environnement autorisé : 139 tests Rust réussis le 2026-11-12 (9 tests explicitement ignorés : benchmarks et Docker).
- [x] Retirer Python du dépôt et de la chaîne de release ; 8 tests de packaging migrés en Rust, sans exécuter de binaire ARM ni modifier le système hôte.
- [x] Valider le workflow GitHub et les scripts d'archive/installation OpenRC : fmt, Clippy sans avertissement, tests et check avec lockfile, build release AMD64, ShellCheck 0.11.0 et actionlint 1.7.12 réussis le 2026-11-12.
- [ ] Terminer les A/B DNS p50/p95/p99, CPU par succès, débit, erreurs et RSS à 1/32/256 clients ; aucun candidat hors réseau ne justifie une optimisation de production.
- [ ] Mesurer première panne, sondes et reprise avec upstreams retardés/congestionnés ; conserver le timeout par défaut tant que ces mesures manquent.
- [ ] Mesurer le démon et les pics de reload avec un corpus réel, puis confirmer les compromis mémoire du cache pré-parsé.
- [ ] Revalider le conteneur Linux AMD64 et les runners/cache/publication sur l’instance Forgejo cible.
- [x] Comparer les dépendances verrouillées à une base de vulnérabilités disponible : interrogation OSV des 230 paquets après mises à jour sur la branche `security`, sans avis retourné. Cette vérification porte sur les avis connus de la base consultée.
- [ ] Faire valider **manuellement par le mainteneur** ARM64, Alpine Linux et Raspberry Pi avant le déploiement réel.

Procédures : [maintenance](docs/maintenance.md), [installation et validation Alpine](docs/alpine.md). La bêta publique est autorisée après CI ; la validation physique Raspberry Pi reste manuelle et non effectuée.

## Gestion autonome — v0.2.0-beta.2

- [x] CLI install/update/check/version/uninstall/purge, bootstrap BusyBox, vérification SHA-256, verrouillage et rollback avec récupération après interruption.
- [x] Tests AMD64 : 149 réussis, 10 ignorés par défaut ; test OpenRC Alpine AMD64 ignoré par défaut exécuté séparément avec succès. fmt, Clippy sans avertissement, check avec lockfile, ShellCheck 0.11.0 et actionlint 1.7.12 validés le 2026-11-12.
- [x] Compiler et inspecter l’ELF AArch64 musl statique sans l’exécuter ; ne constitue aucune validation ARM64 ou Raspberry Pi. Zig 0.15.2 émet un avertissement bénin sur l’option historique du linker `-O1`.
- [x] Vérifier sur Alpine AMD64 isolé : OpenRC start/restart/reload/stop, santé UDP/TCP, UID non-root, seule capacité effective CAP_NET_BIND_SERVICE et refus d’installation non-root. Test rendu obligatoire dans le workflow avant publication.
- [x] CI distante et téléchargements publics de v0.2.0-beta.1 validés ; la vérification manuelle a révélé une collision entre le binaire brut et le dossier extrait. Procédure corrigée dans v0.2.0-beta.2 avec un dossier d’extraction séparé.
- [x] CI complète de v0.2.0-beta.2 réussie (run 43278685338), prerelease publique publiée. Les cinq assets ont été téléchargés anonymement dans une Alpine AMD64 fraîche sans ajout de paquet ; sommes SHA-256, extraction manuelle et correspondance des fichiers vérifiées. `update --check` reconnaît la bêta 2. Aucun binaire ARM exécuté.
- [ ] Validation physique par le mainteneur : installation sys Alpine AArch64, reboot, mise à jour/rollback et purge interactive sur Raspberry Pi 5. Aucun essai ARM64 effectué.

- [x] Simplifier le README (160 → 49 lignes) et déplacer les détails Docker, développement et utilisation dans `docs/` ; exemple TOML toujours testé, liens locaux vérifiés, fmt/Clippy/check validés et 149 tests réussis (10 ignorés) le 2026-11-12.

## Correctif CLI préparé — 2026-11-13

- [x] Administration : priorité à `--socket`, puis à l’entrée locale présente, puis à la socket OpenRC présente ; aucun repli après erreur et aucun changement des chemins du serveur.
- [x] Raccourcir la commande README : téléchargement complet en mémoire avant exécution, sans fichier temporaire ni pipeline ; échec de téléchargement testé.
- [x] fmt, Clippy sans avertissement et check avec lockfile validés ; relance complète : 153 tests réussis, 10 ignorés. Le premier passage a rencontré deux échecs intermittents dans les tests de verrouillage existants, absents à la relance complète.
- [x] Correctif publié dans v0.2.0-beta.3 ; la bêta v0.2.0-beta.2 exige encore `--socket` pour OpenRC.

## État du cache et présentation — 2026-11-13

- [x] Ajouter `light-dns cache status` (TOML) : activation, entrées, mémoire pondérée, limites, TTL maximal, hits et vidages cumulés ; socket automatique et priorité explicite conservées.
- [x] Vérifier avec fixtures locales : vide, rempli, hit, lecture sans requête DNS, vidage et désactivation par reload ; aucune dépendance ajoutée ni modification du chemin des requêtes DNS.
- [x] Rendre le README plus lisible avec navigation, fonctionnalités mises en évidence et sections séparées ; conserver les détails dans `docs/`.
- [x] fmt, Clippy sans avertissement, check avec lockfile et 153 tests validés (10 ignorés) ; commande cache status destinée à v0.2.0-beta.3.

## Publication v0.2.0-beta.3 — 2026-11-13

- [x] CI complète réussie (run 43413226014), prerelease publique publiée ; les cinq assets téléchargés anonymement dans Alpine AMD64, sommes SHA-256 et extraction vérifiées. Aucun binaire ARM exécuté.
- [x] CLI AMD64 de la bêta 2 : `update --check` affiche « Installée : 0.2.0-beta.2 ; disponible : 0.2.0-beta.3 », sans mutation système.
