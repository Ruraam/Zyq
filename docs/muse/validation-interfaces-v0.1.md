# ZYQ — validation des interfaces avant v0.1

Interfaces choisies par SubQ faute de spécification, à valider par
Rom avant gel. Recommandation Muse par ligne.

## Lot 2
- Manifeste --manifest / <script>.manifest — valider
- Noms de capacités fs.read fs.write env args stdin process.run — valider
- --json diagnostics stderr — valider
- Ouverture paresseuse lines() — valider
- CRLF normalisé — valider

## Lot 3
- Format expand S-expressions + plan — valider
- Codes check 0/2 — valider
- REPL ans, multilignes — valider
- Plafond run 1 Mio/canal, truncated — valider
- Stdin enfant vide — valider
- exit 0-255 — valider

## Lot 4 / B4 / D4
- ExitSignal, EvalOutcome/RunOutcome, HostValue — valider
- Setters limites, MAX_VALUE_DEPTH 128 — valider
- Intersection capacités hôte — valider (cohérent D1)
- Extension trait Host B4 — valider
- Unités D4 : fuel=ticks, mémoire=octets, deadline/timeout=ms — valider
- E_TIMEOUT récupérable, enfant direct seul tué — valider
  (arbitrages D4-bis déjà tranchés par Rom)
