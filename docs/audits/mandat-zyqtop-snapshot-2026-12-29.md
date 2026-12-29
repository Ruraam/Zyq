# Mandat ZYQTOP snapshot (GO Rom 2026-12-29)

## But
Premier outil système 100 % Zyq : moniteur snapshot type
`top -bn1`, sans modification de la stdlib, sans Rust ni Bash
de contournement. Prouver que Zyq produit un vrai outil.

## Base et branche
- Dépôt `Ruraam/Zyq`, base `main` `71e7d80` (v0.1.1).
- Branche `feat/zyqtop-snapshot` depuis `main`.
- Fichier principal `examples/zyqtop.zyq` (ou `apps/zyqtop.zyq`
  si l'exécutant justifie ; un seul emplacement).
- Aucune modification des crates Rust. Si une capacité manque,
  s'arrêter et rapporter, ne pas contourner.

## Périmètre fonctionnel
1. En-tête déclaratif `# zyq: --allow fs.read,args` (exigence
   déclarée, pas un octroi ; l'utilisateur accorde via CLI).
2. CPU global depuis `/proc/stat` (ligne `cpu`), compteurs
   bruts et pourcentage depuis le boot, étiqueté comme tel
   (pas de delta temporel sans horloge, ne pas inventer).
3. Mémoire depuis `/proc/meminfo` : total, disponible, libre,
   swap total/libre, en Mio/Gio lisibles.
4. Charge depuis `/proc/loadavg` : 1/5/15 min, tâches.
5. Processus : `list_dir("/proc")`, entrées numériques
   seulement ; pour chaque PID lire `/proc/<pid>/stat` et
   `/proc/<pid>/status` (VmRSS) si présent.
   - Parser `stat` depuis la **dernière** parenthèse fermante
     (le champ `comm` peut contenir espaces et parenthèses).
   - PID disparu entre listage et lecture : toléré, compté,
     jamais fatal. Données incomplètes : ligne marquée ou
     omise avec compteur, jamais de crash.
6. Tri via argument : `--sort pid|mem|cpu` (défaut `mem`),
   `--limit N` (défaut 20), aide `--help` du script.
   `cpu` = temps CPU cumulé (utime+stime jiffies), étiqueté
   cumulé, pas un pourcentage instantané inventé.
7. Affichage ANSI sobre, lisible sans couleur si `NO_COLOR`
   ou sortie non terminale détectable ; sinon texte simple
   assumé et documenté. Colonnes PID, nom, état, CPU cumulé,
   RSS.
8. Aucun `run`, aucun signal, aucune écriture fichier.

## Preuves exigées
- Exécution réelle du script avec le binaire Zyq v0.1.1 ou
  build de la branche, capacité `fs.read,args` accordée
  explicitement, sortie complète collée au rapport.
- Refus propre sans `--allow fs.read` (erreur capacité).
- Test du parsing `comm` avec espaces/parenthèses : fixture
  ou fonction isolée démontrée, entrée et sortie.
- Mesure : temps d'exécution du snapshot et nombre de PID
  lus/omis sur la machine d'essai, environnement nommé.
- CI verte sur la branche (le script ne doit casser aucun
  test ; ajouter un test d'exemple seulement si le harnais
  existant le permet sans modifier les crates).

## Interdits
- Modifier la stdlib ou les crates Rust.
- Rafraîchissement périodique, clavier, signaux : lots
  ultérieurs sur GO distincts.
- Fusion, tag, release sans GO distinct de Rom.
- Présenter un pourcentage CPU instantané non mesuré.

## Rapport attendu
Branche et tête, fichier créé, sorties réelles (nominal,
refus capacité, parsing comm), mesures, limites honnêtes,
CI. Arrêt avant fusion.
