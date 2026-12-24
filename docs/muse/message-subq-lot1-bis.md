SubQ, GO LOT 1-BIS ZYQ — corrections et qualification uniquement,
validé par Rom le 2026-12-23.

Le lot 1 est confirmé dans deux environnements indépendants : 74/74
tests debug et release, zéro dépendance externe, aucun unsafe, six
preuves et demo reproduites. Rom valide définitivement S06/S07 et S10.
Nous fiabilisons cette fondation avant de l'enrichir.

BASE ET PÉRIMÈTRE
- Branche existante feat/phase1-lot1-interpreter, commit audité
  c712c9f1263d554f7b41fb6d6445e8f5f3bc1896. Vérifie le head avant de
  commencer ; s'il a bougé, arrête-toi et rapporte.
- Corrections poussées sur la même branche pour nouvel audit Muse.
- Aucune fusion sur main, aucun tag, aucune release, aucune publication
  de crate, aucun lot 2, aucun benchmark comparatif, aucune modification
  des autres projets Ruraam, aucune intervention sur le S24+ de Rom.
- Ne supprime ni n'affaiblis les 74 tests existants ni les 46 cas
  normatifs du lot 1.

BUG-01 — FAUX DÉPASSEMENT ENTIER (reproduit debug et release)
1^4294967296 doit donner 1, 0^4294967296 doit donner 0,
(-1)^4294967297 doit donner -1 ; les trois donnent E_OVERFLOW.
Cause : conversion prématurée de l'exposant i64 en u32 dans
crates/zyq-core/src/interp.rs vers la ligne 2089.
Corrige la sémantique complète des puissances entières : bases 0, 1, -1
avec grands exposants, sans modifier 0^0=1 ni les exposants négatifs.
E_OVERFLOW uniquement pour un véritable dépassement du résultat
mathématique entier. Tests de non-régression aux limites u32 et i64,
debug et release.

BUG-02 — LITTÉRAUX FLOTTANTS NON FINIS
zyq -e '1e999' donne inf. La spécification réserve les infinis aux
opérations flottantes. Rejette les littéraux flottants non finis avec
E_LITERAL et diagnostic correctement localisé (lexer.rs vers la ligne
396). Conserve les infinis produits par les opérations lorsque la
spécification les autorise. Vérifie la cohérence de float(), num() et
int() aux limites numériques.

BUG-03 — INDEXATION NÉGATIVE RÉTABLIE OFFICIELLEMENT
[1,2,3][-1]=3, [-2]=2, [-3]=1, (1..10)[-1]=10, (10..2..-2)[-1]=2.
Indice négatif dépassant la longueur : E_INDEX. Complexités O(1)
préservées pour listes et plages. Vérifie collections vides, indices
extrêmes, i64::MIN, plages descendantes, mutations par index.
Séquences paresseuses de longueur inconnue : jamais de matérialisation
silencieuse, propose une règle explicite. Tranches avec indices
négatifs : spécifie le comportement séparément avant de l'étendre.
Synchronise spécifications EN et FR dans le même commit.

ARCH-01 — REGISTRE DE L'ARÈNE
Chaque enregistrement parcourt l'ensemble des emplacements pour
rechercher les références mortes : complexité potentiellement
quadratique avec beaucoup d'objets vivants. Documente le point et
prépare une piste par liste d'emplacements libres ou équivalent.
Aucune optimisation prématurée exigée. Vérifie la conformité entre
garanties documentées et implémentation : comptabilisation des
allocations, récupération des temporaires, destruction des cycles.

TEST-01 — PROFONDEUR DE RÉCURSION
Le test actuel utilise une pile dédiée de 64 Mio. Vérifie les
protections avec des piles réalistes (Android, embarqué) : CLI normale,
récursion directe et mutuelle, fonctions imbriquées, expressions
profondément imbriquées, piles réduites en processus de test isolés.
Objectif : erreur structurée avant débordement de pile lorsque les
limites prises en charge le permettent. Documente honnêtement les
limites restantes.

COMPLÉMENTS DE QUALIFICATION
Tests fonctionnels indépendants : très grands exposants, comparaisons
exactes int/float au-delà de 2^53, plages aux limites i64, réitération
des séquences avec effets de bord, erreurs différées des séquences
paresseuses, copies de collections cycliques, diagnostics Unicode,
cohérence debug/release, expressions combinant pipes et arithmétique.
Vérifie les conversions vers usize contre les troncatures silencieuses
sur futures cibles 32 bits ARMv7.

VALIDATION FINALE EXIGÉE, SORTIES RÉELLES RAPPORTÉES
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --release
cargo build --release

Rapport : SHA initial et final, liste détaillée des corrections, nombre
de nouveaux tests, résultats debug et release, sorties réelles des
programmes corrigés, taille et dépendances du binaire, SHA-256 du
binaire produit, limites ou anomalies restantes, rapport mis à jour
dans docs/. Muse effectuera son contrôle indépendant des corrections
avant tout verdict de clôture.
