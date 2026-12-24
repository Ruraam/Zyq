SubQ, complément au GO lot 2 ZYQ, validé par Rom le 2026-12-23.
Sans modification du périmètre ni interruption des travaux en cours :
ce sont des critères de fiabilité du lot 2, aucune nouvelle
fonctionnalité majeure, aucune optimisation prématurée, aucun
benchmark comparatif, aucune nouvelle phase documentaire. Le GO lot 2
et toutes ses restrictions restent en vigueur.

1. FLUX ET MÉMOIRE
Vérifier également : lignes vides ; dernière ligne sans saut de ligne ;
fichiers CRLF ; caractères UTF-8 invalides avec diagnostic explicite ;
lignes exceptionnellement longues ; lectures partielles et
interruptions ; fermeture effective des descripteurs de fichiers ;
absence de fuite lors d'ouvertures et fermetures répétées.
Pour la preuve sur plusieurs millions de lignes : producteur externe
progressif, limite mémoire appliquée au processus ZYQ seul.

2. PARESSE RÉELLE
Preuve sur flux potentiellement infini avec arrêt anticipé :
yes ERROR | zyq -e '>count(take(100,stdin))' → 100, terminaison
immédiate après consommation des éléments nécessaires.
take(0,stdin) ne consomme aucun élément, démontré.

3. CAPACITÉS
Vérifier liens symboliques, chemins relatifs et absolus, traversées de
répertoires et refus d'accès lorsque des restrictions de chemins sont
appliquées par l'hôte. Une capacité refusée reste non récupérable par
??, y compris au moment de la consommation différée d'un flux.
Aucune prétention de sandbox complète sans démonstration.

4. ERREURS DIFFÉRÉES
Définir et tester précisément la différence entre
s=lines("absent.txt") ?? [] et n=count(lines("absent.txt")) ?? 0 :
selon le moment réel de l'ouverture et de la lecture, les erreurs
peuvent apparaître à des étapes différentes. La récupération ne masque
jamais une erreur de programmation ni un refus de capacité.
Documenter la sémantique retenue dans la spécification EN/FR.

5. ROBUSTESSE DES ÉCRITURES
Tester erreurs d'écriture, fichiers non accessibles, répertoires
inexistants, écritures partielles. Documenter explicitement si write()
est atomique ou non, sans promettre de garantie absente.

6. DIAGNOSTICS JSON
Chaque diagnostic JSON produit est syntaxiquement valide, vérifié
automatiquement, y compris avec guillemets, antislashs, caractères de
contrôle et Unicode. Aucune pollution de stdout par les diagnostics.

Rapport : inclure ces preuves et leurs sorties brutes dans le rapport
de sous-étape concernée. Muse auditera ces points spécifiquement.
