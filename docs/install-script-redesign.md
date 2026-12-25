# Zyq — Cahier des charges pour la refonte de `install.sh`

## 1. Objectif

Faire de `install.sh` un installateur accessible aux utilisateurs qui souhaitent simplement installer Zyq, sans devoir installer Rust ou Cargo.

**Principe : le binaire précompilé est la méthode d’installation par défaut. La compilation depuis les sources reste disponible via une option explicite.**

Dépôt : https://github.com/Ruraam/Zyq

## 2. Modes d’installation

### Installation standard — par défaut

```sh
curl -fsSL https://raw.githubusercontent.com/Ruraam/Zyq/main/install.sh | sh
```

Comportement attendu :
- Détecter automatiquement l’architecture et l’ABI.
- Sélectionner un binaire précompilé compatible depuis les releases officielles.
- Télécharger le binaire.
- Vérifier son SHA-256 à partir des métadonnées officielles de la release.
- Installer Zyq dans `~/.local/bin/zyq`.
- Ne nécessiter ni Rust ni Cargo.
- Ne pas demander de privilèges administrateur.

Si la plateforme n'est pas prise en charge, afficher une erreur explicite et proposer la compilation depuis les sources. Ne jamais sélectionner silencieusement un binaire approximativement compatible.

### Compilation depuis les sources

```sh
./install.sh --build
```

Comportement attendu :
- Vérifier la présence de Cargo.
- Compiler avec `cargo build --release -p zyq-cli`.
- Installer le binaire obtenu.
- Afficher clairement les dépendances nécessaires.

Permettre également :

```sh
./install.sh --build --prefix "$HOME/.local"
```

### Installation système

```sh
./install.sh --system
```

Comportement attendu :
- Installer le binaire précompilé dans `/usr/local/bin`.
- Demander les privilèges uniquement au moment de l'installation, si nécessaire.
- Ne jamais exécuter le téléchargement ou la compilation avec des privilèges élevés.

### Installation système avec compilation

```sh
./install.sh --system --build
```

Compiler depuis les sources puis installer dans `/usr/local/bin`.

## 3. Options CLI de l’installateur

Prévoir :
- `--help` : afficher l'aide.
- `--version` : afficher la version de Zyq.
- `--build` : compiler depuis les sources.
- `--system` : installation système.
- `--prefix PATH` : choisir le préfixe d'installation.

Refuser les combinaisons incohérentes et documenter les valeurs par défaut.

## 4. Lancement simple des programmes Zyq

L’installation doit aussi supprimer la nécessité de saisir des chemins techniques longs tels que `./target/release/zyq` pour utiliser le langage.

### Exécution directe d’un fichier source

Après installation et configuration du PATH, l’utilisateur doit pouvoir lancer un programme avec une commande courte :

```sh
zyq hello.zyq
```

Le mode fichier existant doit être conservé. Ne pas imposer à l’utilisateur de passer par le répertoire du dépôt, le binaire Cargo ou un chemin absolu vers l’exécutable Zyq.

### Lancement des programmes installés

Pour un programme installé avec `zyq install`, l’objectif est de pouvoir appeler directement son nom depuis le terminal :

```sh
hello
```

L’installation doit donc placer le lanceur dans un répertoire présent dans le PATH, ou expliquer précisément comment rendre le répertoire choisi accessible. Le lanceur doit appeler le runtime Zyq installé, sans dépendre du répertoire courant ni du chemin de compilation.

Ne pas confondre :
- `install.sh` : installe le runtime/outil Zyq lui-même ;
- `zyq install` : installe un programme écrit en Zyq afin qu’il soit lançable par son nom.

### Configuration du PATH

- Privilégier `~/.local/bin` pour l’installation utilisateur.
- Détecter si ce répertoire est déjà dans le PATH.
- S'il ne l'est pas, afficher une instruction courte et adaptée au shell détecté.
- Ne pas modifier silencieusement les fichiers de configuration du shell.
- Pour `--system`, utiliser un répertoire système standard déjà présent dans le PATH, dans la mesure où la plateforme le garantit.

### Tests de lancement

Tester :
- `zyq hello.zyq` après installation utilisateur depuis un répertoire quelconque.
- L'exécution de `hello` après `zyq install`.
- L'exécution après ouverture d'un nouveau shell.
- Le comportement lorsque `~/.local/bin` n'est pas dans le PATH.
- L'absence de dépendance envers `target/release` et le répertoire du dépôt.
- La gestion des espaces dans les chemins et des arguments transmis au programme.

Ne pas introduire de syntaxe incompatible avec le CLI existant sans justification et tests de non-régression.

## 5. Sécurité et robustesse

- Utiliser HTTPS pour les téléchargements.
- Ne jamais télécharger ou installer un binaire sans vérifier son SHA-256.
- Ne pas exécuter un binaire avant sa vérification.
- Refuser les architectures et ABI non qualifiées plutôt que choisir un binaire approximativement compatible.
- Télécharger dans un répertoire temporaire sécurisé.
- Nettoyer les fichiers temporaires à la sortie, y compris en cas d'interruption.
- Installer de manière atomique pour éviter de laisser une installation partielle.
- Préserver l'ancien binaire si l'installation échoue.
- Ne jamais utiliser `sudo` pour le téléchargement ou la compilation.
- Ne pas utiliser `curl | sh` dans la documentation de compilation : cette méthode est réservée à l'installation standard.

## 6. Compatibilité

Respecter strictement les plateformes réellement publiées et qualifiées dans les releases Zyq.

Ne pas prétendre prendre en charge Android/Bionic natif, ARMv7, Windows ou les plateformes non validées sans qualification et tests spécifiques.

La détection doit distinguer les ABI GNU et musl lorsque les binaires disponibles le nécessitent.

## 7. Documentation

Mettre à jour le README :
- Installation standard sans Rust.
- Installation depuis les sources avec `--build`.
- Installation utilisateur et installation système.
- Exécution directe d'un fichier avec `zyq fichier.zyq`.
- Installation et lancement d'un programme par son nom.
- Architectures et plateformes prises en charge.
- Explication de la vérification SHA-256.
- Dépannage : architecture non prise en charge, dépendances manquantes, permissions et PATH.

Bien distinguer l'installation du compilateur Zyq (`install.sh`) de `zyq install`, qui installe des programmes écrits en Zyq.

## 8. Tests obligatoires de l’installateur

Tester au minimum :
- Détection des architectures et ABI.
- Sélection du bon asset.
- Vérification SHA-256 valide et invalide.
- Téléchargement interrompu.
- Installation utilisateur sans privilèges.
- Installation système avec privilèges limités à l'écriture finale.
- Échec de compilation sans altération de l'installation existante.
- Préservation de l'ancien binaire en cas d'échec.
- Options CLI et combinaisons invalides.
- Absence de Cargo en mode standard.
- Plateforme non qualifiée.

Ne pas effectuer de tests destructifs sur les répertoires système.

## 9. Organisation Git

- Créer une branche dédiée depuis `main`.
- Ne pas modifier directement `main`.
- Ne pas fusionner automatiquement.
- Faire un commit après chaque lot terminé et vérifié.
- Pousser les commits sur GitHub.
- Fournir un rapport des fichiers modifiés, des tests exécutés et des éventuelles limites.

## 10. Critères d'acceptation

Le travail est accepté lorsque :

1. Un nouvel utilisateur peut installer Zyq sans Rust ni Cargo.
2. Le binaire installé correspond exactement à son architecture et son ABI.
3. Son intégrité est vérifiée avant installation.
4. La compilation depuis les sources reste accessible par `--build`.
5. L'installation utilisateur ne nécessite pas de privilèges.
6. L'installation système ne demande des privilèges que pour l'écriture finale.
7. Une erreur ne détruit jamais une installation fonctionnelle.
8. Un fichier Zyq se lance avec `zyq fichier.zyq`, sans chemin vers le binaire de build.
9. Un programme installé avec `zyq install` se lance par son nom depuis le terminal.
10. Le README et les tests correspondent au comportement réel.

**Priorités : simplicité pour l'utilisateur final, intégrité des binaires et conservation d'une voie de compilation pour les développeurs.**

---

Ce document décrit le comportement cible. Il n'autorise pas à considérer l'installateur ou le lancement simplifié comme implémentés tant que le code et les tests n'ont pas satisfait les critères ci-dessus.
