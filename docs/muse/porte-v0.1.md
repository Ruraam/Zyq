# ZYQ — porte v0.1 (préparée le 2026-12-23, rien lancé)

État : consolidation D1–D6 clôturée, main 68d7d66, 311 tests,
MSRV 1.85.1, musl statique, qualification S24+ PRoot et UML
réussie le 2026-12-23 au soir.

## Décisions de Rom requises
1. Validation des interfaces choisies par SubQ (lots 2, 3, 4, B4, D4) :
   manifeste, noms de capacités, --json, ouverture paresseuse lines(),
   CRLF, format expand, codes check, REPL/ans, plafond run 1 Mio,
   stdin enfant vide, exit 0-255, process.run, ExitSignal, HostValue,
   setters limites, MAX_VALUE_DEPTH 128, unités D4.
2. Gel de périmètre v0.1 : aucune fonctionnalité nouvelle avant tag.
3. Qualification i7-860 Debian x86-64 (fiche de test prête).
4. Vérifications nom avant publication large : crates.io, PyPI,
   GitLab, Codeberg, marques INPI/EUIPO.
5. Forme de publication : tag v0.1.0, release GitHub avec binaires
   musl ARM64/x86-64 et SHA-256, ou tag seul.

## Hors périmètre v0.1 (réserve)
Error-handling avancé, CSV, modules, HTTP/regex/dates/crypto,
écriture atomique, confinement par chemins, flux binaires, VM,
benchmarks comparatifs.
