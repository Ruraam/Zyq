SubQ, DERNIÈRE CORRECTION LOT 3 ZYQ — étiquette de complexité des
tranches dans expand, validée par Rom le 2026-12-23.

Base : branche feat/phase1-lot3-dicts-tools, head audité des deux
côtés cb32c6c84df056bc219c9cb9e8f9ec0d0b88e546 (183/183 debug et
release). Main à ebe85a6 (README), à préserver à la fusion.

Réserve mineure de l'audit final ChatGPT, confirmée par Muse dans le
code : expand annonce O(k) pour une tranche de liste, alors que
index_value() passe par list_snapshot(obj) qui clone la liste
entière avant de sélectionner. Coût actuel réel : O(n+k) en temps
et en mémoire supplémentaire, n = longueur de la source, k =
longueur du résultat.

Corrige uniquement l'indication de complexité dans expand et son
test associé pour annoncer le coût réel. Aucun chantier
d'optimisation, aucun changement de comportement, aucun des 183
tests supprimé ni affaibli.

Validation : cinq commandes Cargo habituelles, sorties réelles,
rapport docs/phase1-lot3-report.md mis à jour (SHA, taille et
SHA-256 du binaire, limites restantes dont cette dette
d'implémentation consignée pour la phase d'optimisation).

Après confirmation indépendante Muse et ChatGPT sur le commit
final : clôture du lot 3 et fusion sur main après validation de Rom,
en préservant le README. Lot 4 sur autorisation distincte.
