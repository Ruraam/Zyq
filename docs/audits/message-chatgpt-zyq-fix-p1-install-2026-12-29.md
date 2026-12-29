# Message à ChatGPT — correctif P1 install (GO Rom 2026-12-29)

```text
ChatGPT, GO de Rom : corrige le P1 que ta revue a trouvé, lui
seul. Base : Ruraam/Zyq, branche fix/audit-correctifs-sans-bash,
tête 282cacc. Ta revue archivée : docs/audits-muse,
docs/audits/revue-chatgpt-zyq-282cacc-2026-12-29.md.
Pousse le correctif sur la même branche, arrêt avant fusion.

Défaut, crates/zyq-cli/src/main.rs ensure_safe_install_dir :
le chemin répertoire existant contrôle propriétaire root et
mode & 0o022 == 0, le chemin création (create_dir_all) ne
contrôle ni l'un ni l'autre. Umask 000 en root = répertoire
0777, script remplaçable par un utilisateur local, exécuté par
le lanceur avec ses capacités.

Correctif exigé, minimal :
1. Après création, forcer le mode 0o755 du répertoire créé,
   indépendamment de l'umask, avant tout dépôt de fichier.
2. Appliquer ensuite exactement les mêmes contrôles que le
   chemin existant : pas de lien symbolique, répertoire,
   propriétaire root, mode & 0o022 == 0. Factoriser la
   validation si c'est propre, sans affaiblir le contrôle root
   en production.
3. Test automatisé prouvant le mode sûr après création sous
   umask permissif, via une couture testable si le contrôle
   root empêche le test direct en CI non-root. Le test doit
   échouer sur le code actuel.
4. Aucun autre changement : P2/P3 de ta revue (parents
   symboliques, transaction script+lanceur, temporaire
   abandonné, chemins en dur) restent en réserve, hors lot.
   Pas de mode Bash, pas de fusion, tag, release ni bump.

Preuves attendues dans ton rapport : diff complet, fmt et
clippy -D warnings, compteurs de tests réels debug et release
(367 avant), numéro et verdict CI sur le nouveau commit,
nouvelle tête de branche. Si tu ne peux pas pousser depuis ta
session, arrête-toi et dis-le avec le diff complet, sans
improviser un autre canal.
```
