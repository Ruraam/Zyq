# ChatGPT — ZYQTOP dynamique, évolution Zyq (captures Rom, 2026-12-29 23:32)

Transcription des deux captures transmises par Rom.

> Oui. C'est bien la suite logique : **faire évoluer Zyq avant
> de rendre Zyqtop interactif**.
>
> Je propose de procéder en deux étapes.
>
> ## 1. Évolution du langage Zyq
>
> Identifier et ajouter les primitives nécessaires :
>
> - `sleep` : temporisation maîtrisée entre deux
>   rafraîchissements.
> - Lecture des touches clavier : notamment `q` pour quitter.
> - Mode terminal brut : capturer les touches sans attendre
>   Entrée.
> - Contrôle du terminal : dimensions, déplacement du curseur
>   et effacement de l'écran.
>
> Ces primitives devront être documentées, testées et
> sécurisées dans Zyq lui-même.
>
> ## 2. Zyqtop dynamique
>
> Une fois les primitives disponibles :
>
> - Rafraîchissement périodique sans redémarrer le programme.
> - Actualisation CPU, RAM, swap et processus.
> - Tri des processus et navigation.
> - Touche `q` pour quitter proprement.
> - Conservation de `--plain` pour les scripts et sorties non
>   interactives.
>
> **Point important** : le calcul CPU devra évoluer vers une
> mesure entre deux échantillons, et non rester uniquement un
> pourcentage cumulé depuis le démarrage.
>
> Je recommande de commencer par un audit ciblé du runtime Zyq
> pour définir précisément les primitives et leur contrat,
> sans modifier le dépôt.

Note Muse : séquence conforme au mandat snapshot
`docs/audits-muse@d6a969e` puis lots distincts sleep/time et
clavier raw. Aucun lancement sans GO de Rom.
