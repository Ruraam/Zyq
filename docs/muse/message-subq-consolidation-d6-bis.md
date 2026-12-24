D6-bis — contre-audit ChatGPT NO-GO fusion, un reliquat, sur
feat/consolidation-d6-maintenance (head 60bdc8d). Les 311 tests
sont conservés.

wait_with_timeout() : vérifier l'échéance avant d'accepter un
statut de fin de child.try_wait() — si le délai expire pendant
spawn() ou la création des lecteurs, un enfant déjà terminé ne
doit pas être accepté sans contrôle d'expiration. Le budget
--run-timeout inclut le temps de lancement.

Test permanent déterministe avec --run-timeout 0 couvrant
l'échéance expirée dès le retour du lancement. Tests de timeout
existants conservés. Cinq commandes rejouées sur 1.85.1 et stable,
résultats réels publiés. Nouveau commit sur la branche, sans
fusion ni tag. Aucun nettoyage opportuniste, aucune suppression
d'archives.

Ré-audit Muse puis ChatGPT après correction. Fusion après les
deux GO et validation explicite de Rom.
