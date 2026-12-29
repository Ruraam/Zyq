# Rapport T1 v2 — Zyq Terminal API (relayé par Rom, 2026-12-30)

Base `spec/terminal-api-v1` HEAD `c4a0b90`, seul fichier modifié
localement `docs/spec-terminal-api-v1.md`, aucun push, aucune CI,
aucun code.

Décisions intégrées : `ISIG` conservé, pas de token `ctrl_c` v1,
profil termios normatif champ par champ, mutation limitée à
`terminal_read`, vocabulaire clavier fermé (ASCII, enter, tab,
backspace, escape, flèches, unknown), ESC seul après 50 ms max,
séquence max 16 octets, timeout 0 poll à 2 147 483 647 ms,
diagnostics `E_UNSUPPORTED`/`E_RANGE`/`E_TYPE`/`E_IO`,
restauration jamais masquée, méthodes Host par défaut non
paniquantes, capacité dédiée `terminal` indépendante de `stdin`,
checklist d'intégration et matrice d'acceptation T2 avec gate.

Cohérence code vérifiée : frontière Host, capacités fermées,
runtime gate, checker statique, mapping std, diagnostics.
Aucune implémentation terminal dans le code actuel.

Verdict rapporteur : T1 v2 validable documentairement sous
réserve de revue indépendante ; T2 non démarrable avant
arbitrage : dépendance POSIX `libc` ou équivalent, stratégie
signal async-signal-safe, signatures Rust exactes, payload
diagnostic restauration.

Rapport intégral relayé par Rom dans le fil ZYQ le 2026-12-30
00:23 ; ce fichier en conserve la substance et les décisions.
