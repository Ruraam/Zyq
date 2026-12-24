SubQ, LOT 3-BIS ZYQ — corrections ciblées des audits indépendants
Muse et ChatGPT, dans la continuité du lot 3, validé par Rom le
2026-12-23.

Base : branche feat/phase1-lot3-dicts-tools, head audité
7dbb275a54b5a29013a982b0a927760fb0ebf99c, main toujours à cf536f9.
Vérifie le head avant de commencer ; s'il a bougé, arrête-toi et
rapporte. Aucune fusion, tag, release, lot 4, benchmark ni
optimisation prématurée. Aucun des 168 tests existants supprimé ni
affaibli. Ce message remplace tout complément antérieur sur le lot 3.

Conformes aux deux audits : 168/168 tests debug et release, fmt et
Clippy propres, dictionnaires cycliques et ordre d'insertion, run
sans shell avec capture simultanée plafonnée, expand/check sans
effets de bord sur les programmes testés.

BUG-08 — BLOQUANT — CONTOURNEMENT DES CAPACITÉS DANS LE REPL
Avec un manifeste vide, zyq --manifest empty.manifest -e
'>read("test.txt")' refuse correctement, mais la même expression dans
zyq --manifest empty.manifest --repl lit le fichier ; run() y est
également autorisé. Cause : les capacités calculées sont ignorées à
l'appel de spawn_repl() et run_repl() appelle systématiquement
engine.grant_all_capabilities().
Transmets les capacités accordées au REPL ; teste les refus sur
chaque capacité concernée, y compris avec ?? (refus non récupérable).

BUG-09 — INCOHÉRENCES CHECK / EXÉCUTION
Faux positif : f()=x / x=1 / >f() s'exécute (1) mais check produit
E_UNDEFINED. Faux négatif : i:1..1 { f()={break}; f() } passe check
(code 0) mais l'exécution produit E_BREAK.
Examine la résolution des captures et la réinitialisation du contexte
de boucle à l'entrée d'une fonction ou d'une lambda. Clarifie et
documente la sémantique des captures de variables déclarées après la
définition de la fonction, specs EN/FR synchronisées ; check et
exécution doivent raconter la même histoire.

BUG-10 — PLANS EXPAND INCORRECTS
sort(x)=x / >sort(42) s'exécute (42) mais expand affirme
statiquement un tri avec matérialisation. lines(x)=[1,2] /
>lines("unused")|(_*2) s'exécute ([2, 4]) mais expand annonce un
flux paresseux. Le planificateur identifie les primitives par leur
nom sans vérifier leur liaison réelle : une fonction redéfinie doit
être analysée comme dépendante des valeurs lorsque son comportement
ne peut pas être prouvé.
expand annonce aussi une complexité moyenne O(1) pour get alors que
la recherche actuelle est linéaire et documentée comme telle :
affiche la complexité réelle ou inconnue, jamais devinée.

BUG-11 — PANIC SUR STDOUT FERMÉ
--repl et expand paniquent sur pipe stdout fermé (codes 1 et 101,
message de panic sur stderr). Réutilise le traitement BrokenPipe
existant dans tous les chemins de sortie concernés : sortie propre,
silencieuse, code 0, convention normative inchangée.

BUG-12 — CLÉS BOOL ET INT INCOMPATIBLES (audit Muse)
d={}; d[true]=1; d[1]=2 → E_TYPE bool/number. Pareil pour
get(d,1,99), 1 in d et group_by([true,1], (_)). Alors que
unique([true,1]) distingue [true, 1] et true==1 reste une erreur de
type. La spécification autorise les clés bool et int : elles
coexistent comme deux clés distinctes. L'identité de clé distingue
les types puis compare au sein du type, avec la cohérence numérique
déjà exigée (1 et 1.0 même clé, -0.0 et 0.0 même clé, 2^53 et
limites i64 sans fusion silencieuse, NaN refusé). Tests : insertion,
lecture, get avec défaut, in, group_by, unique, égalité de
dictionnaires contenant les deux clés, true==1 toujours E_TYPE.

COMPLÉMENTS DE ROBUSTESSE REPL
- Une entrée multiligne incomplète à EOF ne doit pas être
  silencieusement abandonnée avec code 0.
- Les diagnostics d'une fonction définie lors d'une entrée
  précédente ne doivent pas mélanger les offsets de l'ancienne entrée
  avec le texte source de l'entrée courante.

CRITÈRES DE CLÔTURE DU LOT 3-BIS
- Reproduction et correction des cinq anomalies et des deux
  compléments, tests de non-régression pour chacun.
- Validation des cinq commandes Cargo habituelles en debug et
  release, sorties réelles.
- Documentation EN/FR synchronisée, rapport
  docs/phase1-lot3-report.md mis à jour avec preuves brutes, SHA,
  taille et SHA-256 du binaire, limites restantes.
- Qualification ARM64 et x86-64 sur le commit final.
- Nouvelle vérification indépendante par Muse et ChatGPT sur ce
  même commit. Aucune fusion sans validation de Rom, vérification de
  main après fusion, lot 4 sur autorisation distincte.
