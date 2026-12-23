# Spécification ZYQ 0C-bis — Consolidation normative (FR)

Statut : amendements normatifs du 2026-12-23. En cas de conflit avec
`specification-0c-fr.md`, **ce document gagne**. Texte anglais synchronisé :
`specification-0c-bis-en.md`.

## 1. Priorités corrigées et parenthésage canonique

La grammaire 0C était incohérente : elle lisait `1..10|f` comme `1..(10|f)`.
Formes canoniques : `1..10|f` = `(1..10)|f` ; `1..10..2|f` =
`(1..10..2)|f` ; `a|f|g` = `(a|f)|g` ; `a|(_*2)+1` = `(a|(_*2))+1` ;
`a+b|f` = `a+(b|f)` (le pipe lie plus fort que `+` sur l'opérande droit,
écrire `(a+b)|f` pour l'autre lecture) ; `a|?(_>2)|(_^2)` =
`(a|?(_>2))|(_^2)` ; `+/(2..100..2)^2` = `+/((2..100..2)^2)` = 171700 ;
`(+/a)^2` élève la somme au carré ; `-2^2` = -4 ; `2^-2` = 0.25 ;
`2^3^2` = `2^(3^2)` = 512 ; `a??b??c` = `a??(b??c)`, paresseux ;
`i:1..10 >i` itère sur `1..10` avec corps `>i`.

## 2. Grammaire complète

EBNF complète dans le texte anglais, identique. Points normatifs : mots-clés
`if else while return break continue const local true false none and or not
in` ; **`for` est supprimé**, l'itération est `i:collection` ; `in` est un
opérateur de comparaison (`x in coll` → bool), pas de `not in` ; `+/` et
`*/` ne sont des jetons uniques qu'en position préfixe, donc `a+/b` est une
erreur de syntaxe, jamais une réduction ; continuation de ligne dans les
parenthèses/crochets/accolades, après opérateur binaire, virgule, `|`, `|?`,
`??`, `..`, `=`, et avant une ligne commençant par `|` ; bloc contre
dictionnaire décidé par position et anticipation bornée, jamais par les
types ; tranche grammaticale `a[1..3]`, index et masque de même grammaire
`a[expr]` distingués par le type de valeur, documenté ; interpolation
`"{expr}"` à accolades imbriquées, `\{` littéral ; symboles inutilisés
supprimés (`?` seul, `for`).

## 3. Égalité structurelle contre élément par élément

Préférence de Rom adoptée : `==`/`!=` sont **structurels**, toujours un bool
scalaire — `[1,2,3]==[1,2,4]` → `false`, longueurs différentes → `false`
sans erreur, dictionnaires comparés sans tenir compte de l'ordre,
imbrication récursive, `1==1.0` vrai, `1==true` erreur de type, NaN != NaN.
Les comparaisons d'ordre sont **vectorisées** : `a>2` masque de bool,
`a>b` élément par élément à longueurs égales exigées. `eq(a,b)` donne
l'égalité élément par élément en masque, diffusion du scalaire, longueurs
incompatibles = erreur.

## 4. Placeholders : transformation formelle

`(_*_)` → `x->x*x` ; `(_1-_2)` → `(x,y)->x-y` ; `(_^2+1)` → `x->x^2+1` ;
`((_+1)*2)` → `x->(x+1)*2`, parenthèses internes de simple regroupement ;
`contains(_,"ERROR")` → `x->contains(x,"ERROR")` ; `split(_," ")[2]` →
`x->split(x," ")[2]` ; `a|(_+sum(b|(_*2)))` →
`map(x->x+sum(map(y->y*2,b)), a)`, le `_` interne lie la fonction interne.
Les parenthèses sans placeholder ne créent jamais de fonction. Arité,
mélange `_`/`_n`, `_0`, trous, placeholder hors parenthèses : erreur
`E_PLACEHOLDER` localisée avec suggestion.

## 5. Variables et fermetures

Affectation = liaison existante la plus proche, sinon déclaration locale. Le
compteur est normatif : `counter()={ n=0; ()->{ n=n+1; n } }` puis
`c(),c(),c()` → `1 2 3`. Capture par référence, mutations ultérieures
visibles, `local` masque et capture indépendamment, variable de boucle
fraîche à chaque itération, constantes capturées par valeur de fait,
collections partagées. Déclarations de fonctions hissées dans leur bloc
(récursion directe et mutuelle), variables non hissées.

## 6. Mémoire : arène d'instance, destruction garantie

`Rc` seul ne récupère pas les cycles à la destruction — corrigé. Chaque
objet du tas est alloué dans une **arène d'instance** et enregistré avec un
identifiant interne. À la destruction, l'arène vide de force toutes les
cellules et collections enregistrées, dans l'ordre d'enregistrement, brisant
tous les cycles de façon déterministe, puis libère l'arène. Valeurs exposées
à l'hôte : copiées ou poignées liées à la durée de vie de l'instance, usage
après destruction = erreur propre. Allocations comptabilisées en octets
contre la limite d'instance (`E_MEMORY_LIMIT`). Aucune garantie absolue
anti-OOM : allocations de l'hôte, fonctions natives et fragmentation restent
hors comptabilité.

## 7. Cas limites numériques

`i64::MIN / -1` = `9223372036854775808.0` ; `i64::MIN // -1` = erreur
`E_OVERFLOW` ; `i64::MIN % -1` = `0`. Littéral `-9223372036854775808`
accepté, magnitude `2^63` seulement sous moins unaire immédiat.
`int(float)` tronque vers zéro, NaN/infinis/hors bornes = `E_CONVERT`.
Exposant négatif → float, `pow` IEEE 754 ; reproductibilité bit à bit
garantie seulement pour l'arithmétique entière et `+ - * /` flottants, pas
pour les transcendantes — dit, pas surpromis. `-0.0` préservé, égal à
`0.0`, affiché `"-0.0"`. Inversion de plage à pas `i64::MIN` : direction et
magnitude non signée en interne, jamais de négation de `i64::MIN`.

## 8. Bibliothèque standard v1

Table complète des signatures dans le texte anglais : pour chaque primitive,
signature, comportement sur vide, erreurs, paresse, complexité, capacité.
Points normatifs : map/filter sur liste → liste, sur plage → liste
matérialisée, sur flux → flux paresseux ; points de matérialisation exacts
`sort unique group_by list(x)`, indexation de flux, consommation par
`count/sum/fold` ; mutation pendant itération = `E_MUTATION` par compteur de
version, jamais de saut silencieux ; arrêt anticipé garanti pour
`first/any/all/take`, y compris fermeture du fichier ; `split` n'est pas du
CSV ; `stdin` et `lines(path)` en O(plus longue ligne).

## 9. Sécurité et embarquement

Capacité absente du manifeste : refusée si manifeste présent en CLI,
accordée sans manifeste en CLI, seulement si l'hôte l'accorde en embarqué.
Refus = `E_CAPABILITY`, jamais récupérable par `??`. Limites mémoire,
récursion (défaut 1000), fuel/échéance, taille de sortie : erreurs
structurées propres. `exit(code)` en embarqué lève un `ExitSignal` rendu à
l'hôte, **ne termine jamais le processus hôte**. `run()` : sorties plafonnées
(défaut 16 Mio), `"truncated":true` au-delà, signal = `{"code":none,
"signal":n}`, échec de démarrage = `E_IO` opérationnelle récupérable.
Appels natifs bloquants : responsabilité de l'hôte, échéances coopératives.
Instances strictement séparées, sans globaux ni arène partagés.

## 10. Corrections finales (2026-12-23, font foi)

Grammaire : niveau binaire unique avec montée de priorité normative, la
duplication `additive`/`sum_expr` est supprimée, une seule dérivation par
expression. Priorités croissantes : `??` droite · `or` · `and` ·
comparaisons/`in` non associatives · `..` non associatif · `+ -` · `* / // %`
· `| |?` à opérande d'étape seulement · unaire/réduction · `^` droite ·
postfixe. Toutes les formes canoniques du §1 en découlent ; pipe sur
scalaire = `E_TYPE` ; la source d'itération ne consomme jamais une
comparaison, donc `i:1..10 >i` est sans ambiguïté. Sauts de ligne ignorés
dans `()`, `[]`, accolades de dictionnaire et après opérateurs ;
**significatifs dans les accolades de bloc**. `{a:1}` en expression =
dictionnaire, en instruction = bloc contenant une itération. Aucune syntaxe
de méthode en v1 : `get(d,k,defaut)`, jamais `d.get(...)`. Productions
`postfix_index`, `call_expr`, `block_expr` définies dans le texte anglais.

Paresse arbitrée : séquence paresseuse réitérable `seq` adoptée.
Liste transformée → liste, plage/`seq` transformée → `seq`, flux transformé
→ flux, matérialisation explicite par `list(x)`. Les deux sommes de carrés
sur un milliard échouent en `E_OVERFLOW` sans allocation massive.
Ré-itérer une `seq` ré-exécute sa fonction, effets et première erreur
préservés par itération. `count`/`sum`/`fold` consomment sans matérialiser.
Erreur paresseuse observable au tirage de l'élément fautif ; flux en erreur
fermé (`E_STREAM_CLOSED`) ; flux partiellement consommé reprend à sa
position ; capacité `fs.read` vérifiée à la création de `lines(path)`.

Arène : registre en références **faibles** et gardes de comptabilité, les
temporaires sont libérés normalement, emplacements réutilisés, seuls les
objets encore vivants à la destruction sont vidés de force. Aucun emprunt
`RefCell` tenu pendant un appel utilisateur ou natif, réentrance =
`E_REENTRANT`, jamais de panique Rust. Collections cycliques : égalité par
paires visitées, affichage `[...]`/`{...}`, copie préservant le cycle.

Bibliothèque : `list(x)`, `append(list,x)` mutant, `concat(a,b)` pur,
`last_error()`, `count_true(mask)` distinct de `count` ; `len(str)` en
points de code Unicode O(1) par longueur stockée ; clés de dictionnaire
`none`/bool/int/float/str, `1` et `1.0` même clé, `-0.0` et `0.0` même clé,
NaN refusé.
