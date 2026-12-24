SubQ, CORRECTION FINALE LOT 3 ZYQ — deux résidus mineurs des audits
indépendants, validée par Rom le 2026-12-23.

Base : branche feat/phase1-lot3-dicts-tools, head audité
f164fe731acc030d22c4d01a217dcae0e64618ec. Main a avancé de cf536f9 à
ebe85a68a632e623e0bd38203906caefcbcee2ce (README uniquement, poussé
par Muse sur demande de Rom) : préserve cette évolution lors de la
future fusion, sans écrasement. Aucune fusion, tag, release, lot 4,
benchmark ni optimisation prématurée. Aucun des 181 tests existants
supprimé ni affaibli.

Conformes aux deux audits sur f164fe7 : BUG-08 capacités REPL,
BUG-09 check/exécution, BUG-11 pipe fermé, BUG-12 clés bool/int,
entrée REPL incomplète à EOF. Le problème de sécurité du REPL est
résolu ; aucun nouveau défaut bloquant du moteur principal.

1. BUG-10 RÉSIDUEL — COMPLEXITÉ DES INDEXATIONS DANS expand
>[1,2,3][[true,false,true]] et >[1,2,3][1..2] annoncent tous deux
"[static] index on list: O(1)". Correct pour une indexation entière
simple, incorrect pour un masque ou une tranche, qui impliquent un
parcours et une allocation dans l'implémentation actuelle.
Distingue ces opérations : complexité réelle quand elle est prouvée,
dépendante des valeurs ou inconnue sinon. Jamais de complexité
devinée. Tests de non-régression sur index entier, masque et tranche.

2. REPL — ORIGINE DES DIAGNOSTICS DES FERMETURES IMBRIQUÉES
printf 'f()=()->missing\ng=f()\ng()\n' | zyq --repl donne
E_UNDEFINED à 2:1, sans le texte de la définition fautive. La
fermeture retournée hérite de la source de l'entrée courante plutôt
que de celle de la fonction qui la crée.
Examine la sauvegarde et la restauration de current_source autour de
l'exécution des corps de fonctions, y compris les sorties sur erreur.
Test de non-régression sur la reproduction ci-dessus.

3. TEST HERMÉTIQUE (audit Muse)
bug08_repl_honors_granted_capabilities lit /etc/hostname et suppose
un contenu non vide : il échoue dans un environnement où ce fichier
fait 0 octet, alors que le comportement produit est correct. Rends
le test hermétique avec un fichier temporaire créé par le test,
sans affaiblir l'assertion.

CRITÈRES DE CLÔTURE
- Corrections et régressions ci-dessus, 181 tests conservés.
- Cinq commandes Cargo habituelles en debug et release, sorties
  réelles.
- Documentation EN/FR synchronisée si la sémantique affichée change,
  rapport docs/phase1-lot3-report.md mis à jour avec preuves brutes,
  SHA, taille et SHA-256 du binaire, limites restantes.
- Qualification ARM64 et x86-64 sur le commit final.
- Confirmation indépendante Muse et ChatGPT sur ce même commit,
  puis clôture du lot 3 et fusion après validation de Rom, en
  préservant le README de main. Lot 4 sur autorisation distincte.
