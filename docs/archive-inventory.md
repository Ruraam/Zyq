# ZYQ — Inventaire des doublons avant suppression d'archives (D6)

Statut : inventaire seulement. **Aucun fichier n'est supprimé en D6.**
Toute suppression d'archive fera l'objet d'une décision distincte de Rom,
après relecture de cet inventaire.

Méthode : `git ls-files` (fichiers suivis uniquement), SHA-256 de chaque
fichier, recherche des collisions de hachage, puis `diff` pour les paires
de même nom divergentes. Les artefacts de build (`target/`, non suivis)
sont hors périmètre. Aucun fichier d'archive au sens format (`.zip`,
`.tar`, `.gz`, `.bak`, `.patch`, `.deb`, `.apk`) n'est suivi dans le dépôt.

## Paires strictement identiques (7)

Chaque paire a le même SHA-256 des deux côtés : le contenu est intégralement
présent à `docs/<nom>` et à `docs/history/<nom>`.

| Fichier | SHA-256 (les deux copies) |
|---|---|
| `architecture-0d.md` | `fb13d9fe9543a87761cf14dda062f19c6668c64fabf962a6f91503e91d6ca64c` |
| `phase-0a-decisions-zyq.md` | `cc954ac842cfcd18b21b5eb2cbf156a72c1b9230954c04646b5329e0e4290f38` |
| `corpus-0b-zyq.md` | `ce4c129f3359b9d629b37c87e9cb6b27326a35afe4897ce4ee73948f006c8e2c` |
| `specification-0c-fr.md` | `d12ef73a973f345a8932f1d2838211f9cc33837aa96a56d3ffc01198b19a1486` |
| `specification-0c-bis-fr.md` | `9c02778ecdc3c11ba460368f8ec5462e4bc5c65281523d0d2b905b87129d89c8` |
| `specification-0c-en.md` | `63574d8d1f27e471d6c166a7abe38544b3675f811cccd46ad11451d8e262b2f4` |
| `specification-0c-bis-en.md` | `1160e1ebda22a4efff2a7a8fc8b2358dd652830b3c62bf6ce14e69169e817b2a` |

Recommandation (décision Rom requise) : supprimer à terme l'un des deux
côtés de chaque paire — par convention, garder la copie de travail dans
`docs/` et retirer la copie redondante de `docs/history/`, ou l'inverse ;
le contenu reste de toute façon dans l'historique Git. Aucune référence
entrant vers un chemin `docs/history/…` précis n'a été trouvée dans le
dépôt (seules des mentions génériques du dossier), mais un contrôle des
liens externes éventuels reste à faire avant suppression.

## Paires divergentes — ne pas supprimer sans relecture (2)

| Fichier | `docs/` (taille, SHA-256) | `docs/history/` (taille, SHA-256) |
|---|---|---|
| `corpus-normatif.md` | 4397 o, `5fee817dbbe1393001cb3a8afc9aea22baf7e2f5793384e9f9275e24c8563f65` | 3305 o, `7d50728276b73785d72bff6dee54b4139d3aba280ff63a7e4832566f6a1cb72b` |
| `message-subq-phase1-lot1.md` | 3472 o, `4349542ff721bd7f463c0237d9ee64dc419ad5cfbcdc91f634b811a7c586cada` | 3133 o, `450acb724f9eb9e3501c4f4aaf20e8fd0fdcd711b27aab33aaa935674f44940f` |

Dans les deux cas la copie `docs/` est plus longue que la copie
`docs/history/` : la copie d'archive est une version antérieure, pas un
copié-collé. Recommandation : conserver les deux tant qu'une relecture
diff par diff n'a pas établi que la version courte n'apporte rien ; à
défaut de décision, ne rien supprimer.

## Hors doublons

- `.assets/banner.svg` : fichier unique, aucune copie suivie.
- `examples/demo.zyq`, `crates/zyq-cli/examples/{embedding,limits}.rs` :
  noms et contenus distincts, aucun doublon.
- Générations de spécifications (`specification-0c*`, `specification-2b-*`,
  `specification-en/fr`) : documents distincts et assumés, pas des doublons.
