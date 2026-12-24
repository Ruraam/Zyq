# ZYQ — matrice différentielle Cell/Ref (exécutée 2026-12-24)

Oracle Rust, binaire release du dépôt. Cas définis, exécutés,
comparés distingués ; vérificateur IR en attente d'existence.

| Cas | Source | Oracle | Statut |
|---|---|---|---|
| Capture par référence, modification observable | x=10 / f()=x / x=20 / >f() | 20 | exécuté, comparé |
| Alias partagé entre fermetures | à exécuter | — | défini |
| Cellule fraîche par itération | à exécuter | — | défini |
| Fermeture échappée | à exécuter | — | défini |
| Référence pendante | rejet vérificateur | — | en attente IR |
| Cellule immuable store | rejet vérificateur | — | en attente IR |
| Capture implicite | rejet vérificateur | — | en attente IR |

Premier cas prouvé expérimentalement : la capture est bien par
référence (20, pas 10). La capture par valeur est réfutée par
l'oracle.
