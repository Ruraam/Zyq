# Spécification du langage ZYQ (normative consolidée)

Le texte anglais `specification-en.md` fait foi ; cette traduction est
synchronisée. Elle remplace les documents historiques de `history/`.
Rien n'est implémenté ; « v1 » est livrée en lots (`roadmap.md`,
`test-matrix.md`).

## 1. Charte

ZYQ (« Zik », `.zyq`, `zyq`) — *Write less. Run fast.* Langage généraliste,
interprété, ultra-concis, Rust stable depuis zéro, indépendant de SPYK.
Compression sémantique : chaque construction courte supprime du bruit ou
expose une opération entière au moteur. Aucun LLVM/JIT/compilation
utilisateur obligatoires. Léger, portable, rootless. Construire d'abord,
benchmarks ensuite, aucune promesse sans mesures.

## 2. Lexique

UTF-8, ASCII de base, identifiants sauf `_`/`_1` réservés et mots-clés
`if else while return break continue const local true false none and or not
in`. Commentaires `#`, shebang ignoré, chaînes à interpolation imbriquée,
aucune syntaxe de méthode (`get(d,k,defaut)`). `+/`/`*/` jetons uniques
seulement en position préfixe. Sauts de ligne ignorés dans `()`, `[]`,
accolades de dictionnaire et après opérateurs ; significatifs dans les
blocs.

## 3. Grammaire et algorithme de lecture

EBNF complète dans le texte anglais, identique. Imbrication syntaxique bornée par un budget de récursion partagé de 128
(expressions, parenthèses, listes, dictionnaires, appels, chaînes unaires,
puissances, blocs, instructions, chaînes else-if, interpolations) :
dépassement = `E_SYNTAX` sur le jeton fautif, jamais panic ni débordement
de pile. Les limites par défaut supposent au moins 8 Mio de pile pour un
hôte embarqué ; un hôte à pile plus petite doit abaisser le budget de
profondeur d'appel et ne peut prétendre aux mêmes garanties.

Séparateur obligatoire entre
deux instructions : `x=1 y=2` et `>1 2` sont `E_SYNTAX`. Algorithme
normatif : la source d'un pipe est une plage dont les bornes sont des
expressions arithmétiques sans pipe ni plage, gloutonnes ; les étapes
s'appliquent ensuite à la source entière ; `+ - * /` combinent des
expressions pipe complètes. Formes canoniques uniques : `1..10|f` =
`(1..10)|f`, `1..10..2|f` = `(1..10..2)|f`, `1+1..10+1` = `2..11`,
`a+b|f` = `a+(b|f)`, `a|f+1` = `(a|f)+1`, `a*b|f` = `a*(b|f)`,
`a|f*b` = `(a|f)*b`, `a|f|g` = `(a|f)|g`, `+/(2..100..2)^2` = 171700,
`-2^2` = -4, `2^3^2` = 512, `a??b??c` associatif à droite paresseux,
`i:1..10 >i` sans ambiguïté. Pipe sur scalaire = `E_TYPE`.

## 4. Types, égalité, vectorisation

Dynamique strict, aucune coercition ni truthiness. `==` structurel toujours
scalaire, ordre vectorisé en masque, `eq(a,b)` élément par élément,
arithmétique vectorisée à diffusion scalaire et longueurs égales exigées,
`a|f` map, `a|?p` filtre booléen, `x in coll` booléen.

## 5. Placeholders

Un groupe parenthésé forme une fonction implicite seulement en position
formatrice : étape de pipe, argument d'une primitive d'ordre supérieur
(`map filter fold group_by any all sort_by find_first`),
valeur d'affectation/retour, appel en étape de pipe. `((_+1)*2)` →
`x->(x+1)*2` et `(_+(_*2))` → `x->x+(x*2)` : parenthèses internes de
regroupement. `a|(_+sum(b|(_*2)))` → `map(x->x+sum(map(y->y*2,b)), a)` :
le groupe interne est une étape de pipe, fonction indépendante. Mélange
`_`/`_n`, `_0`, trous, placeholder sans groupe formateur : `E_PLACEHOLDER`.

## 6. Variables, fermetures, mémoire

`x=` liaison la plus proche ou déclaration locale, `local` masque, `const`
non réaffectable. Collections par référence ; `copy()` superficielle, sauf
autoréférence directe vers la racine copiée qui pointe sur la copie ; les
cycles indirects référencent toujours les objets imbriqués d'origine.
Compteur 1 2 3, capture par itération, fonctions hissées. Les captures
étant par référence, un nom déclaré plus tard dans une portée englobante
(`f()=x` puis `x=1`) est visible si `f` est appelée après cette
déclaration ; un appel avant est `E_UNDEFINED`. `check` accepte ces
captures avant si le nom est déclaré quelque part dans le programme, et
signale les noms déclarés nulle part. Arène d'instance
à registre faible : temporaires libérés normalement, destruction
déterministe des cycles restants, aucun emprunt tenu pendant un appel,
réentrance `E_REENTRANT`. Collections cycliques sans récursion infinie. Enregistrement
d'arène amorti O(1) (scan périodique et liste libre). Limite mémoire
d'instance optionnelle, comptabilisée approximativement sur les objets
enregistrés et les tampons temporaires natifs cumulés (matérialisations
imbriquées additionnées, libérés à l'abandon) : dépassement en `E_MEMORY`
structuré, sans garantie anti-OOM absolue.

## 7. Numérique

Dépassement et division par zéro en erreurs, `0^0=1`, cas `i64::MIN`
spécifiés, littéraux flottants non finis refusés (`E_LITERAL`, les infinis
ne viennent que d'opérations), reproductibilité bit à bit limitée à
l'entier et aux quatre opérations flottantes, réductions gauche→droite,
plages inclusives paresseuses sûres aux bornes, opérations O(1) sur plage.

## 8. Collections, séquences, flux

`list` matérialisée, `range` et `seq` paresseuses réitérables, `stream`
paresseux à consommation unique. Transformation : liste→liste,
plage/`seq`→`seq`, flux→flux, `list(x)` matérialise. Consommer n'est pas
matérialiser. Propriété des flux : `first(s)` tire un élément et laisse
`s` ouvert, le second `first(s)` rend le suivant ; `take/any/all` laissent
le reste ; fermeture à épuisement, erreur ou dernière référence abandonnée
— un flux temporaire se ferme après arrêt anticipé, un flux conservé reste
ouvert. Les chaînes dérivées `map`/`filter`/`take`/`drop` suivent la même
règle : une erreur ferme le flux dérivé et libère sa chaîne source, la source
restant ouverte tant qu'une autre référence la maintient en vie. Mutation pendant itération `E_MUTATION`, réaffectation sans effet
sur l'itération en cours. Dictionnaires en ordre d'insertion, clés
none/bool/int/float/str, `1`=`1.0`, NaN refusé. L'identité de clé est
d'abord typée : `true` et `1` sont deux clés distinctes ; entre nombres la
comparaison exacte ci-dessus s'applique.

Indexation : `a[i]` à base 0. Pour `list`, `range` et `str`, un `i` négatif
compte depuis la fin (`-1` = dernier élément) et tout indice hors
collection est `E_INDEX` ; l'indexation des listes et plages reste O(1),
même aux extrêmes i64. Une `seq` paresseuse a une longueur inconnue : un
indice négatif sur une seq est `E_INDEX` (matérialiser avec `list(s)`
d'abord), un indice non négatif ne tire qu'au plus `i+1` éléments. Les
tranches (`a[r]` avec une plage) exigent des bornes non négatives en v1
(`E_RANGE` sinon) ; les bornes positives hors collection sont ramenées à
l'intervalle d'indices valide. Toute sémantique de tranche supplémentaire
est spécifiée avant extension.

Flux de lignes : `stdin` et `lines(path)` rendent les lignes sans leur
terminateur `\n` ou `\r\n` ; les lignes vides sont rendues et une dernière
ligne sans terminateur l'est aussi. L'UTF-8 invalide est un `E_IO`
opérationnel, et une ligne de plus de 8 Mio aussi (mémoire de ligne
bornée). `lines` ouvre paresseusement au premier tirage : `s=lines("absent") ?? []`
garde un flux dont la consommation ultérieure échoue, tandis que
`n=count(lines("absent")) ?? 0` récupère le `E_IO` au moment du tirage. Un
flux est un handle partagé à consommation unique : `take(0,s)` ne tire
rien et deux `first(s)` rendent deux éléments successifs. Les ressources se
ferment à épuisement, sur erreur (`E_STREAM_CLOSED` ensuite) ou à
l'abandon de la dernière référence. `zyq -` lit le programme sur stdin, le
flux `stdin` est alors indisponible (`E_CAPABILITY`). L'hôte décide de la
politique de chemins : la CLI v1 n'implémente aucun bac à sable de chemins et
les permissions du système s'appliquent ; un manifeste de capacités ne
restreint que des classes de capacités. L'arithmétique directe sur un flux
(`stream + 1`) n'est pas fusionnée en v1 : `E_TYPE`, à écrire `s|(_+1)`.

## 9. Erreurs et `??`

Syntaxe et programmation jamais récupérables ; opérationnelles et `none`
récupérables par `??` paresseux, diagnostic par `last_error()`. Pas de
try/catch en v1. Diagnostics à code stable, position, suggestion. Erreurs
différées de flux localisées sur l'expression qui a créé le flux si elle
existe (`lines(path)`), sinon sur l'appel qui consomme (`count(stdin)`) ;
`E_STREAM_CLOSED` suit la même règle.

## 10. Bibliothèque standard v1

`append` mute, `concat` pur, `+` jamais concaténation,
`split` pas du CSV, `len(str)` O(1). Capacités : `stdin`, `lines`, `read`,
`write`, `list_dir`, `env`, `args`, `run` sans shell à sorties plafonnées,
`exit` en `ExitSignal` embarqué sans tuer l'hôte. Fonctions d'hôte :
`read(path)` rend le fichier entier en chaîne ; `write(path,texte)` crée ou
tronque puis écrit, et n'est **pas atomique** ; `list_dir(path)` rend les
noms triés ; `env(name)` rend la variable ou un `E_ENV` opérationnel. Noms
de capacités : `fs.read`, `fs.write`, `env`, `args`, `stdin`,
`process.run`. `run(argv)` lance sans shell et rend `{"code","out","err"}`
(plus `"signal"` si l'enfant est tué par signal, `"truncated":true` au-delà
de 1 Mio capturé par canal, les deux canaux vidés concurremment, stdin de
l'enfant vide) ; l'échec de lancement est opérationnel. `exit(code)`
termine le processus CLI ; embarqué, il lève `E_EXIT` jusqu'à l'API
publique ExitSignal (lot 4).

## 11. CLI et capacités

Fichier sans affichage implicite, `-e` calculatrice sans double affichage,
REPL avec `ans`, `zyq -` programme sur stdin, `expand`, `check` statique.
Diagnostics stderr, codes 0/1/2, pipe fermé propre. Capacités
requises/accordées/utilisées distinctes, intersection seulement, et rien
n'est accordé par défaut dans aucun mode. La CLI accorde explicitement avec
`--allow` (répétable, CSV) ou `--allow-all` ; `--deny` (répétable, CSV)
l'emporte toujours. Un manifeste ne fait que restreindre et n'accorde
jamais ; un `--manifest` explicite prime sur le `<script>.manifest`
adjacent, sans repli silencieux en cas d'erreur. `--` sépare les options CLI
des arguments du programme. Lire le script et son manifeste est du
chargement de programme, pas la capacité `fs.read` du programme. Instances
séparées.
Options CLI de ressources : `--fuel <n>`, `--memory <octets>`,
`--deadline <ms>` et `--run-timeout <ms>` s'appliquent aux modes
d'exécution (run et REPL). Entiers non signés strictement validés ; valeur
absente ou invalide = erreur d'usage (sortie 2), jamais de repli
silencieux. `--run-timeout` tue et récupère l'enfant direct à expiration et
rend un `E_TIMEOUT` opérationnel récupérable ; les descendants ne sont pas
signalés et peuvent garder des pipes ouverts (limite documentée). SIGINT et
pipe fermé inchangés. Dans le REPL, `--fuel` et `--deadline` sont
réappliqués avant chaque entrée : le budget est par entrée, pas par
session. L'échéance de `--run-timeout` est calculée avant le lancement de
l'enfant direct, de sorte que le temps de lancement est inclus dans le
budget de délai ; l'expiration est vérifiée avant l'acceptation d'un
statut de fin, si bien qu'un `--run-timeout 0` (déjà expiré au lancement)
rend `E_TIMEOUT` même pour un enfant terminé immédiatement.

`--json` rend les diagnostics en JSON sur stderr (`code`, `message`,
`phase`, `span` en offsets UTF-8 avec ligne et colonne en points de code base
1, `suggestion`). `--manifest <fichier>` charge un manifeste explicite
(séparé par espaces ou virgules, commentaires `#`) ; pour un script, le
`<script>.manifest` adjacent est auto-chargé comme restriction si aucun
explicite n'est fourni. Sans option d'autorisation, rien n'est accordé ; un
embarqué n'accorde rien sauf si l'hôte le fait. Un manifeste ne peut que
restreindre : un script ne s'accorde jamais de permission. Requises,
accordées et utilisées sont distinctes.

`zyq expand` affiche la forme dépliée et un plan d'exécution : propriétés
prouvées statiquement marquées `static`, dépendantes des valeurs
`value-dependent`, complexité `unknown` si indéterminable. Il n'exécute
jamais le programme. `zyq check` analyse syntaxe, portées et capacités
déclarées sans rien exécuter ; les capacités réellement utilisées ne sont
observables qu'à l'exécution. Les deux acceptent un fichier, `-e` ou `-`.
`check` sort 0 si propre, 2 s'il rapporte des diagnostics (1 pour usage/E/S).
Une primitive redéfinie par le programme est traitée comme dépendante des
valeurs, et la complexité affichée est la réelle ou inconnue, jamais
devinée.
Sans argument sur un terminal, `zyq` démarre un REPL (`--repl` le force) :
chaque expression est affichée, le dernier résultat non `none` est `ans`,
une erreur conserve la session et son état, une entrée multiligne incomplète
est poursuivie. Dans le REPL, `stdin` est réservé à l'entrée du REPL. Une entrée
incomplète à la fin de l'entrée est une erreur (sortie 2), et un diagnostic
garde la source de l'entrée ayant défini la fonction fautive, sans jamais
mélanger les entrées.

API embarquable : `Engine` est une instance sans état global.
`eval_source` rend une valeur ou un `ExitSignal` ; `exit(code)` est
toujours rendu à l'hôte et ne le termine jamais (la CLI choisit de sortir).
`to_host_value` rend une copie possédée (collections copiées, valeurs
paresseuses opaques, cycles marqués), donc aucune poignée pendante. Les
capacités sont accordées par l'hôte uniquement. Les fonctions natives de
l'hôte sont du code de confiance hors confinement ; une réentrée de `run`
est `E_REENTRANT`, jamais une panique. Fuel, échéance et limite mémoire
approximative optionnels arrêtent un programme emballé par
`E_FUEL`/`E_DEADLINE`/`E_MEMORY` ; `set_deadline_after` ne prolonge ni
n'efface jamais une échéance existante (seul un candidat plus précoce la
resserre, et un candidat non représentable la laisse intacte) ;
`set_deadline` est le remplacement explicite. Le budget est revérifié au début de
chaque évaluation et à chaque élément de flux/collection, et le contrôle
mémoire inclut les matérialisations en cours. Un appel natif bloquant
n'est pas préempté. Le budget de profondeur d'appel est configurable. Les
traversées de valeurs (affichage, égalité structurelle, conversion hôte)
sont bornées ; dépassement = `E_DEPTH`. Sans
terminal ni `--repl`, `zyq` affiche l'usage et sort 2.

## 12. Extensions futures

Modules, CSV/JSON, flux binaires, regex, collecteur de cycles, `freeze`,
try/catch, vérificateur statique, VM bytecode, SIMD, `compact`, opérateurs
Unicode. Hors v1.

## 13. Corrections du deuxième audit (font foi)

Priorités après un pipe : l'architecture en couches est normative —
`additive` combine des produits, `product` combine des expressions pipe,
un pipe applique ses étapes à une source plage entière. L'arithmétique
après un pipe garde donc ses priorités ordinaires : `a|(_*2)*2+1` sur
`[2,4,6]` donne `[9,17,25]`, jamais `(a|(_*2))*(2+1)`. Formes canoniques :
`a|f*2+1` = `((a|f)*2)+1`, `a|f/2-1` = `((a|f)/2)-1`, `a|f-2-1` =
`((a|f)-2)-1`, `a|f+2*3` = `(a|f)+(2*3)`, `a|f*2+3|g` =
`((a|f)*2)+(3|g)`, `a+b|f` = `a+(b|f)`, `a*b|f` = `a*(b|f)`,
`1..10|f` = `(1..10)|f`, `1+1..10+1|f` = `(2..11)|f`. Tests S01–S11 dans
la matrice. Grammaire complétée : `break_stmt`, `continue_stmt`, production
primaire `placeholder`, étapes de pipe avec indexation postfixée
(`stdin|split(_," ")[2]` valide). Table complète de la bibliothèque
réintégrée dans la spécification anglaise normative, autonome sans
`history/`. Classification normative des fonctions : pures, mutantes
(`append`), dépendantes de l'état du moteur (`last_error`, `args`, `exit`),
à capacités, et à effets hérités des arguments. Convention des diagnostics :
ligne/colonne base 1, colonne en points de code Unicode, offsets UTF-8
début/fin exclue, fin de fichier après le dernier caractère, sous-expression
fautive la plus interne.

Portabilité : Rust 1.85.1 minimum (edition 2021). Qualifiés : Linux ARM64
(espace utilisateur type Termux/PRoot et musl statique natif), Linux x86-64
sous QEMU. Non qualifiés : Android Bionic natif, ARMv7, Windows (non
annoncé). Un binaire musl statique lie libc statiquement ; il ne supprime
pas libc.
