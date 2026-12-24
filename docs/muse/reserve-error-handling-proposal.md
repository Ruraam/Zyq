# ZYQ — proposition gestion d'erreurs avancée (réserve, 2026-12-23)

Proposition relayée par Rom, mise en réserve documentée. Ne pas
intégrer telle quelle à la spécification : collisions ci-dessous avec
le modèle validé et implémenté (lots 1 à 3). Aucune transmission à
SubQ, aucun lancement sans validation de Rom.

## À garder comme direction

- Erreur comme valeur de première classe, type distinct, égalité
  structurelle, contexte chaîné.
- Helpers is_error / unwrap_or / with_context / kind / message.
- Diagnostics avec contexte, cohérents avec le format actuel.
- Erreur non rattrapée en embarqué rendue à l'hôte (lot 4).

## Collisions à trancher avant toute adoption

1. `??` : la proposition le limite à none. Le modèle actuel le fait
   réagir aussi aux erreurs opérationnelles (E_IO, E_KEY, E_INDEX,
   E_CONVERT, E_ENV), testé et documenté. Changer = rupture.
2. E_CAPABILITY récupérable dans la proposition ; non récupérable
   par décision validée (un script ne contourne pas un refus de
   l'hôte, y compris en flux différé et au REPL, BUG-08).
3. E_OVERFLOW / E_DIVZERO / E_TYPE récupérables par défaut dans la
   proposition ; erreurs de programmation non récupérables dans le
   modèle actuel. Les rendre attrapables change la philosophie
   stricte et rouvre les audits.
4. try/catch général : explicitement rejeté en v1 lors de la phase
   0C. À rouvrir seulement par décision de Rom, avec grammaire EBNF
   (la proposition n'en donne pas : catch e =>, séparateurs, portée
   de e, valeur du bloc, return/break dans try).
5. Opérateur `?` postfixe : collision visuelle avec le filtre `|?`
   et `??` ; sémantique « contexte pouvant retourner une erreur »
   non définie pour un langage dynamique sans types de retour.
6. Exemples non conformes à la syntaxe réelle : `if !exists(path)`
   (pas de `!` unaire ni de if ainsi formé), `> "Failed:", message(e)`
   (émission multiple non définie), `error = {...}` pseudo-type,
   location {line, column, file} alors que le diagnostic actuel
   porte span UTF-8 complet + suggestion.
7. E_JSON, E_HTTP, E_TIMEOUT : fonctions inexistantes (JSON en
   réserve stdlib, HTTP hors périmètre actuel).

## Chemin recommandé le moment venu

Décision de Rom sur 1 à 4, puis spécification consolidée EN/FR avec
EBNF, corpus d'erreurs, matrice de tests, avant tout code.
