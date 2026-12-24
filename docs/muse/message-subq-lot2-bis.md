SubQ, GO LOT 2-BIS ZYQ — correction ciblée de trois anomalies hors
corpus, dans la continuité du lot 2, validé par Rom le 2026-12-23.

Base : branche feat/phase1-lot2-streams, head audité
757640c50fe6b87ab3ffad243b31461baabc6ba9, main toujours à 26c71a9.
Vérifie le head avant de commencer ; s'il a bougé, arrête-toi et
rapporte. Aucune fusion sur main, aucun tag, aucune release, aucun
lot 3, aucun benchmark, aucune optimisation prématurée. Ne supprime ni
n'affaiblis les 136 tests existants.

BUG-05 — FERMETURE DES FLUX APRÈS ERREUR DE TRANSFORMATION
Reproduit : avec x\n42\n en entrée,
s=stdin|num ; >first(s) ?? 0 ; >first(s) donne 0 puis 42.
La spécification prévoit E_STREAM_CLOSED après erreur ; le descripteur
reste également ouvert avec lines(). La fermeture sur erreur semble
limitée aux sources hôtes dans stream_next() (interp.rs).
- Toute erreur pendant le tirage d'un flux dérivé ferme ce flux :
  tirages ultérieurs en E_STREAM_CLOSED, ressources libérées.
- Vérifier les chaînes map/filter/take/drop, les alias partagés et la
  libération après épuisement d'un flux dérivé.
- Distinguer fermeture du flux dérivé et maintien légitime d'une
  source encore référencée par ailleurs.
- Vérifier les descripteurs sur des milliers de flux dérivés en erreur.

BUG-06 — LOCALISATION DES ERREURS DIFFÉRÉES
printf 'ok\n\xff' | zyq --json -e 'x=1; >count(stdin)' produit E_IO
avec un span vide à 1:1, offsets 0/0.
- Conserver la position de l'expression source ou du point de
  consommation, selon une convention normative explicite, documentée
  dans les spécifications EN/FR.
- Tester également la localisation de E_STREAM_CLOSED.

BUG-07 — DIAGNOSTICS JSON DES ERREURS D'USAGE
zyq --json -e et zyq --json --bad retournent du texte brut sur stderr.
- Harmoniser les erreurs d'usage avec le contrat JSON quand --json est
  présent, code de sortie 2 conservé, stdout jamais pollué.

VALIDATION
- Tests de non-régression pour chaque anomalie, sans affaiblir les 136
  existants ; spécifications EN/FR synchronisées si nécessaire.
- Rejouer intégralement et rapporter les sorties réelles :
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  cargo test --workspace --release
  cargo build --release
- Pousser sur la branche existante, rapport actualisé dans docs/ :
  SHA final, résultats, taille et SHA-256 du binaire, limites restantes.

Muse auditera indépendamment la correction et rendra son verdict
définitif sur la clôture du lot 2. Aucune fusion sans validation de Rom.
