# ZYQ — qualification Android S24+ (PRoot et UML)

Rapport documentaire du 2026-12-23, consolidé depuis les captures
et rapports existants. Aucun nouveau test, aucun code modifié.

## Environnement 1 — Debian PRoot (DebAI-Launcher)
- Binaire installé par SubQ : /root/zyq, ARM64 musl statique D6,
  1 574 152 octets, SHA-256
  510fdafb2c835d0484617071b2db0284fde1716ed2362fb6968d4a376058e81c,
  identique à l'artefact du code 77ce74f (docs/phase2-d6-report.md).
  ldd : not a dynamic executable.
- Fiche 7/7 conforme : 338350 ; [4, 16, 36, 64, 100, 144, 196, 256,
  324, 400] ; 2.5 ; E_CAPABILITY fs.read par défaut (exit 1) ;
  true avec --allow fs.read ; comptage stdin ERROR = 2 ;
  E_FUEL avec --fuel 10 (exit 1).
- Sessions OpenCode et environnement existant intacts.

## Environnement 2 — Debian UML (noyau Ruraam-UML)
- Installation par Rom en ligne de commande : apt cargo/git
  (rustc/cargo 1.85.1+dfsg1-1+deb13u1, Debian 13), clone public
  https://github.com/Ruraam/Zyq, cargo build --release en 55,05 s
  sous le noyau UML, binaire ./target/release/zyq.
- Sorties conformes : 338350 ; E_FUEL --fuel 10 ; true avec
  --allow fs.read ; comptage stdin = 2 ; E_CAPABILITY par défaut.
- Deux erreurs bash de syntaxe (ZYQ tapé sans guillemets), hors ZYQ.

## Comparaison
- Fonctionnel identique des deux côtés sur les commandes exécutées.
- Sécurité : capacités restrictives par défaut prouvées dans les
  deux environnements (E_CAPABILITY, --allow explicite).
- PRoot qualifie le binaire musl statique distribué ; UML qualifie
  en plus la compilation MSRV 1.85.1 sous le noyau Ruraam-UML.

## Limites et non-effectués
- Pas de mesure de temps d'exécution ni de démarrage.
- Version exacte du noyau UML invité non relevée (uname non lancé).
- Binaire UML construit localement, SHA non relevé ; binaire PRoot
  = artefact D6-bis épinglé.
- Fiche complète non rejouée côté UML (5 commandes sur 7 visibles).
- Bionic natif et Termux non qualifiés. i7-860 non qualifié.
