# Sweat (taserob/sweat-lang) — réserve d'observation, 2026-12-23

Langage système natif AI-first, alpha 1.2 : compilateur auto-hébergé
sans LLVM ni libc, binaires ~840 o, ownership/borrow, effets
explicites, contrats requires, diagnostics JSON/SARIF, LSP + MCP
intégrés, AGENTS.md, SDK signé.

Idées à évaluer pour ZYQ (rien lancé) :
- MCP intégré au compilateur/interpréteur : exposer expand/check/
  corpus à un agent sans passer par le shell.
- AGENTS.md comme référence agent versionnée dans le dépôt.
- Diagnostics SARIF en plus du JSON (outillage CI).
- Templates de projet avec garde-fous (forbid unsafe, must_use).
- Fixpoint de bootstrap stage2 == stage3 comme preuve.

Idées pour SPYK : MCP du compilateur, effets algébriques,
diagnostics SARIF.

Différence de stratégie : vitrine large en alpha vs preuve étroite
auditée (ZYQ/SPYK). Ne rien copier sans tri contre le langage réel.
