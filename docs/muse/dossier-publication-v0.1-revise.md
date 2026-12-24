# ZYQ — dossier de publication v0.1 révisé (2026-12-24)

Corrections après audit indépendant NO-GO provisoire. Phase 1
préparation uniquement, aucune exécution.

## Réconciliation des artefacts
- ARM64 musl D6-bis : 1 574 152 o, SHA 510fdafb…e81c, cohérent,
  qualifié PRoot/UML.
- x86-64 musl D5 : 1 667 632 o, SHA
  c57f53dcc85f3737720988a5ba60d681ebf0873d585ccfcd61985f764d4e12d4
- x86-64 musl D6-bis : 1 658 688 o, SHA
  13a7655f8d4cfeba20d7eafb9575d31b684d7903f2e06a16333e982728962725
  Écart expliqué : commits différents D5 contre D6-bis, artefacts
  distincts, ne pas mélanger. Manifeste unique de release à
  figer sur les artefacts D6-bis du commit gelé.
- ARM64 glibc : 1 473 032 o D5, 1 476 408 o D6-bis, même
  explication, référence seulement.

## Provenance par artefact
Commit, target triple, version Rust, configuration release,
linkage, méthode, empreinte recalculée, rapport de qualification
associé — à compléter dans le manifeste unique avant publication.
Reproductibilité D5 ne prouve pas D6-bis automatiquement.

## Vérifications sur le commit gelé
- Zéro dépendance externe : dépendances Cargo uniquement internes
  au workspace (zyq-core, zyq-std), aucune crate externe vérifiée
  dans les manifestes.
- Aucun unsafe : aucune occurrence dans les sources des trois
  crates, vérifié par recherche sur le checkout gelé.
- Run fast : slogan, aucune supériorité de performance revendiquée
  sans benchmark.

## Contrôles complétés
Tag sur commit gelé exact, binaire = commit annoncé, manifeste
unique, contenu des archives, ELF/linkage statique, permissions
et noms, téléchargement indépendant après publication, SHA
recalculés et comparés au manifeste.
