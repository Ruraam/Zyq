# ZYQ — Feuille de route phase 2 (proposition Muse, 2026-12-23)

État de départ : phase 1 clôturée et fusionnée (main `164c9b2` + README
`33f5b9b`), 204 tests, lots 1–4 audités des deux côtés. Aucun chantier
ci-dessous ne démarre sans validation explicite de Rom, lot par lot.
Règles inchangées : tri des propositions contre le langage réel,
spécification avant code, tests dès le premier code, aucune promesse de
performances sans mesures, audits indépendants Muse + ChatGPT sur le
commit final de chaque lot, fusion après validation de Rom.

## Étape A — Validation matérielle (preuve manquante)

- Debian i7-860 (x86_64) et Android/Termux S24+ (ARM64) sur le binaire
  phase 1 : suite de preuves, flux 3M lignes sous limite mémoire,
  exemples README, REPL, expand/check.
- ARMv7 : qualification explicite ou report documenté.
- Sortie : rapport de validation matérielle, limites réelles constatées.
- Décision Rom : organiser maintenant ou après l'étape B.

## Étape B — Spécification JSON + stdlib (réserves triées)

Arbitrages de Rom avant rédaction :
- JSON : clés non-chaînes, cycles, NaN/infinis, entiers au-delà de 2^53,
  profondeur maximale, erreurs récupérables par `??` (type E_CONVERT),
  ordre des clés, `to_json_pretty` indentation.
- Stdlib : `trim_start/trim_end`, `sort_by` (stabilité, clés
  incomparables), `flatten` (un niveau), `zip` (troncature ou
  E_LENGTH), `exists/is_file/is_dir` (capacités, pas de fuite),
  ajout en fin de fichier (nom à trancher, `append` est pris),
  `bool(value)` (conversion stricte ou vérité générale).
- `range(start,end,step)` déconseillé : redondant avec `1..10..2`.
Sortie : spécification consolidée EN/FR + corpus + matrice, auditée
avant tout code. Puis lot d'implémentation dédié.

## Étape C — Error-handling avancé (après B)

Arbitrages préalables obligatoires (collisions documentées dans
`reserve-error-handling-proposal.md`) :
1. `??` réagit aussi aux erreurs opérationnelles — rupture ou maintien.
2. `E_CAPABILITY` non récupérable — maintien recommandé.
3. Erreurs de programmation non récupérables — philosophie stricte.
4. Try/catch général rejeté en v1 — réouverture par décision de Rom,
   avec grammaire EBNF complète.
Direction à garder : erreur valeur de première classe, helpers,
contexte chaîné. Pas d'opérateur `?` sans sémantique définie.

## Étape D — v0.1 (après A, sur autorisation distincte)

- Vérifications de nom restantes : crates.io, PyPI, GitLab, Codeberg,
  marques INPI/EUIPO pertinentes. Description GitHub et topics à poser.
- Validation explicite des interfaces choisies aux lots 2–4 (manifeste,
  noms de capacités, `--json`, formats expand/check, REPL/ans, plafond
  run, ExitSignal/HostValue, setters de limites) — ou ajustement avant
  gel public.
- Tag, release, binaires ARM64/x86_64, notes de version honnêtes
  (limites : clé linéaire, snapshot tranche/masque O(n+k), mémoire
  approximative, profondeur 128, ARMv7 selon A).

## Étape E — Performances (quand Rom dira, pas avant)

- D'abord mesurer : protocole reproductible i7-860 + S24+, aucun chiffre
  comparatif sans conditions énoncées.
- Cibles connues : recherche de clé linéaire, snapshot intégral
  tranche/masque, arène amortie pire cas non O(1), fusion de parcours.
- VM bytecode / SIMD / parallélisation : seulement si les mesures le
  justifient, sous tests différentiels contre l'interpréteur de
  référence (`--reference`).

## Hors périmètre jusqu'à décision contraire

HTTP/réseau, modules/packages, JIT, LLVM, GUI. Chaque proposition
entrante passe au tri ; ce qui ne survit pas va en réserve documentée.

## Recommandations ChatGPT (2026-12-23, soumises à Rom, non validées)

- JSON : clés non textuelles refusées sans conversion ; cycles en erreur
  structurée ; NaN/infinis refusés, jamais null silencieux ; i64 exact
  au-delà de 2^53 (limites JS documentées), hors i64 erreur explicite ;
  clés dupliquées refusées à la lecture ; ordre d'insertion ; limites
  profondeur/mémoire/fuel/échéance respectées ; pretty = 2 espaces ;
  null ↔ none ; JSON invalide = erreur opérationnelle récupérable ;
  tests RFC 8259, Unicode, échappements, aller-retour.
- Stdlib : sort_by stable, clé évaluée une fois par élément ; flatten
  un niveau ; zip E_LENGTH ; count/len distincts ; upper/lower sans
  alias ; append_file(path,text) ; exists/is_file/is_dir sous capacité
  lecture ; bool strict sans truthiness ; CSV lot distinct après JSON.
- Erreurs : préserver ?? et non-récupérables (capacités, ressources,
  programmation) ; distinguer erreur-valeur et erreur-contrôle ; pas
  d'introduction simultanée try/catch + propagation + valeurs.
- v0.1 après qualification matérielle et gel de périmètre, idéalement
  avec JSON ; pas d'objectif mouvant.
- Portabilité : Termux/PRoot ≠ Android natif Bionic, qualifications
  distinctes.
- Modules : hors périmètre immédiat, chantier futur avant gros
  programmes ZYQ.
- Performance : inchangé, référence sémantique = interpréteur actuel.
- Recommandation immédiate ChatGPT : spécification JSON + stdlib,
  sans code avant validation de Rom.

## Périmètre 2B proposé (2026-12-23, sous validation de Rom)

B1 JSON natif (from_json/to_json/to_json_pretty, sans dépendance) ;
B2 chaînes (trim_start, trim_end, find, repeat) ; B3 collections
(sort_by, flatten, zip, enumerate, find_first) ; B4 fichiers/chemins
(append_file, exists, is_file, is_dir, basename, dirname, join_path) ;
B5 maths (clamp, sign, mean, gcd, lcm ; min/max binaires à étudier).
Inventaire Muse sur main 164c9b2 : aucune de ces 24 fonctions
n'existe encore. bool/range reportées. Hors périmètre : CSV, HTTP,
regex, modules, dates, crypto, concurrence, syntaxe, error-handling,
VM, optimisations. Proposition, pas autorisation d'implémentation.

Orientations 2B recommandées par ChatGPT (2026-12-23, sous validation
de Rom) : zip E_LENGTH immédiate/différée selon longueurs connues,
consommation d'un élément supplémentaire documentée ; enumerate
paresseux base 0 ; find_first arrêt immédiat, prédicat booléen strict,
ambiguïté none à arbitrer ; mean float E_EMPTY O(1) ; gcd/lcm positifs,
gcd(0,0)=0, lcm zéro si argument nul, entiers seuls, intermédiaires
élargis, E_OVERFLOW ; clamp E_RANGE si min>max ; sign -1/0/1, NaN à
spécifier ; min/max collection seuls ; repeat 0 vide, négatif E_RANGE,
budget avant allocation ; find index points de code, vide → 0 ;
join_path liste, lexicales sans accès FS. Aucun code avant relecture
conjointe et validation de Rom.

## Réserves R01–R03 (critères opérationnels, soumis à Rom 2026-12-23)

R01 avant B1 : E_JSON lecture récupérable (invalide, doublon, hors
limites) vs sérialisation non récupérable (clé non textuelle, cycle,
NaN/infini) ; E_TYPE, E_MEMORY, E_DEPTH, E_FUEL, E_DEADLINE non
récupérables ; jamais convertir une erreur de ressources en E_JSON ;
tests ?? des deux côtés, last_error(), fallback non évalué si inutile.
R02 avant B5 : mean accumulation f64 gauche→droite depuis 0.0 puis
division ; table normative (2.5, 1.0, E_EMPTY, E_TYPE, inf, -inf,
NaN, NaN, inf sur [1e308,1e308]) ; débordement d'accumulation
documenté ; aucune réassociation/tri/seconde traversée.
R03 à chaque sous-lot : cas exécutables précis (id, programme, mode,
fixtures/capacités, stdout exact, diagnostic/position, code de
sortie, propriétés), lignes scindées, assertions Rust pour l'embarqué.
