# ZYQ — Matrice de tests phase 2B et critères d'acceptation

Chaque cas : identifiant stable, sous-lot, programme, entrées/
environnement, stdout, stderr, code de sortie. Les 204 tests de la
phase 1 sont préservés intégralement, aucun supprimé, ignoré ni
affaibli. Cinq commandes Cargo (fmt, clippy strict, test debug, test
release, build release), zéro crate externe, aucun `unsafe`.

## Critères par sous-lot

- B1 : RFC 8259, Unicode/échappements/paires de substitution,
  aller-retour, i64 exact >2^53, hors i64 refusé, clés dupliquées
  refusées, cycles/NaN/infinis/clés non textuelles refusés, limites
  profondeur/mémoire/fuel/échéance, pretty 2 espaces.
- B2 : trim_start/end cohérents avec trim ; find en points de code ;
  repeat borné avant allocation, E_RANGE/E_OVERFLOW/E_MEMORY.
- B3 : sort_by stable, clé évaluée une fois (compteur d'effets de
  bord), entrée non mutée ; flatten un niveau, comportement par type
  d'entrée (list/range/seq/stream) explicite ; zip E_LENGTH immédiate
  et différée, consommation supplémentaire mesurée ; enumerate
  paresseux sur flux infini avec take ; find_first arrêt anticipé
  prouvé, prédicat strict, ambiguïté none testée.
- B4 : append_file création+ajout, non-atomique documenté ; exists/
  is_file/is_dir sous fs.read, absence vs erreur vs E_CAPABILITY
  distinguées, refus non récupérable ; lexicales sans capacité ni
  accès FS, cas absolus/vides/relatifs par plateforme.
- B5 : clamp E_RANGE ; sign -0.0/0.0/infinis/NaN E_DOMAIN ; mean
  E_EMPTY, flux sans matérialisation, O(1) auxiliaire ; gcd/lcm
  signes, zéros, intermédiaires élargis, E_OVERFLOW, entiers seuls.

## Transversal

- Fuel/échéance/mémoire dans chaque primitive, parcours internes
  inclus (modèle lot 4-ter) ; expand annonce complexités réelles ;
  check connaît noms/arités/capacités ; diagnostics JSON = texte.
- Qualification ARM64 et x86-64 sur le commit final ; Termux/PRoot
  et Bionic natif distingués ; ARMv7 explicitement non qualifié.
- Audits indépendants Muse et ChatGPT sur le commit final ; aucune
  fusion ni publication sans validation de Rom ; aucun code transmis
  à SubQ avant sa validation de la spécification.
