SubQ, correction finale du lot 2 ZYQ — résidu BUG-06, validée par Rom
le 2026-12-23, avec ses critères de clôture définitive du lot 2.

Base : branche feat/phase1-lot2-streams, head audité
856e22c4ed47f222a2d66bbc3878b3f0acd926e1, main toujours à 26c71a9.
Vérifie le head avant de commencer ; s'il a bougé, arrête-toi et
rapporte. Aucune fusion, aucun tag, aucune release, aucun lot 3, aucun
benchmark comparatif. L'objectif est de clôturer proprement le lot 2
avec des critères mesurables, sans transformer chaque audit en
extension permanente du périmètre.

CORRECTION — BUG-06 RÉSIDUEL
La localisation fonctionne pour count(stdin), mais une erreur UTF-8
différée conserve un span vide à 1:1, offsets 0/0, dans :
  x=1; i:stdin { >i }
  x=1; >+/(stdin|num)
La correction actuelle dans call_value() couvre les fonctions natives ;
les chemins d'exécution des boucles et des réductions doivent également
localiser les diagnostics remontés par next_item() dans interp.rs.
- Localisation des erreurs différées dans les fonctions natives,
  boucles, réductions et pipelines imbriqués, selon la convention
  normative déjà documentée.
- Préservation des positions déjà renseignées : ne jamais écraser un
  span existant.
- Tests de non-régression pour ces constructions, sans affaiblir les
  146 tests existants.

CRITÈRES DE CLÔTURE DÉFINITIVE DU LOT 2 (Rom)
1. Conformité fonctionnelle : BUG-05, BUG-06 et BUG-07 intégralement
   corrigés ; fermeture des flux après erreur ou épuisement ; alias et
   consommation partielle respectés ; paresse de ?? et classification
   correcte des erreurs ; capacités de l'hôte respectées ; sorties JSON
   valides, diagnostics exclusivement sur stderr.
2. Non-régression : 146 tests conservés intégralement, nouveaux tests
   des dernières corrections, tous les cas normatifs des lots 1 et 2
   verts, aucun test supprimé, ignoré ou affaibli, aucun panic sur les
   entrées invalides testées.
3. Qualification technique, les cinq commandes réussies avec sorties
   réelles rapportées :
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo test --workspace --release
   cargo build --release
   Zéro crate externe, aucun unsafe ; 3 millions de lignes sous
   192 Mio toujours fonctionnel ; arrêt anticipé sur flux infini et
   pipe fermé conformes ; aucune accumulation de descripteurs sur les
   tests répétés de flux.
4. Documentation et traçabilité : spécifications EN/FR synchronisées,
   matrice normative actualisée, rapport final avec SHA, résultats
   réels, taille du binaire, dépendances et SHA-256, limites restantes
   explicitement documentées, qualification ARM64 et x86-64 sur le
   commit final (ARMv7 à qualifier ultérieurement).
5. Validation finale : commit final poussé sur la branche dédiée ;
   audits indépendants de Muse et de ChatGPT sur ce même commit ;
   aucun défaut bloquant dans le périmètre du lot 2 ; les limites
   architecturales déjà acceptées restent dans la feuille de route,
   sans élargir le chantier ; validation de Rom avant fusion sur main,
   vérification de main après fusion, autorisation distincte pour le
   lot 3.
