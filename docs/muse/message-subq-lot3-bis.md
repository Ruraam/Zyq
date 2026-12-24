SubQ, LOT 3-BIS ZYQ — correction ciblée BUG-08, dans la continuité
du lot 3, validé par Rom le 2026-12-23.

Base : branche feat/phase1-lot3-dicts-tools, head audité
7dbb275a54b5a29013a982b0a927760fb0ebf99c, main toujours à cf536f9.
Vérifie le head avant de commencer ; s'il a bougé, arrête-toi et
rapporte. Aucune fusion, tag, release, lot 4, benchmark ni
optimisation prématurée.

Le lot 3 est par ailleurs conforme à l'audit Muse : 168/168 tests
debug et release reproduits, expand sans effet de bord démontré,
run sans shell, REPL conservant état et ans après erreur.

BUG-08 — CLÉS BOOL ET INT INCOMPATIBLES
Reproduit sur le head audité :
d={}; d[true]=1; d[1]=2   → E_TYPE bool/number
Pareil pour get(d,1,99), 1 in d et group_by([true,1], (_)).
Alors que unique([true,1]) distingue correctement [true, 1], et que
true==1 reste une erreur de type.

La spécification autorise les clés bool et int : elles doivent
coexister comme deux clés distinctes. L'identité de clé ne doit pas
réutiliser la comparaison stricte == qui rejette bool contre nombre ;
elle distingue les types, puis compare au sein du type, avec la
cohérence numérique déjà exigée (1 et 1.0 même clé, -0.0 et 0.0 même
clé, 2^53 et limites i64 sans fusion silencieuse, NaN refusé).

Correction attendue, avec tests de non-régression couvrant :
insertion, lecture, get avec défaut, appartenance in, group_by,
unique, égalité de dictionnaires contenant les deux clés, et le
maintien de true==1 en erreur de type. Aucun des 168 tests existants
supprimé ni affaibli.

VALIDATION
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --release
cargo build --release
Sorties réelles du cas corrigé, rapport docs/phase1-lot3-report.md
actualisé, push sur la même branche. Audits Muse et ChatGPT sur le
commit final ; aucune fusion sans validation de Rom.
