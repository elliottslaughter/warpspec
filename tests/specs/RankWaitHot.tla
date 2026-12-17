---- MODULE RankWaitHot ----
\* Third fails in the third block, after a table growth. A later orbit and its copy find no room.
EXTENDS Naturals, TLC
CONSTANTS a, b
VARIABLES x, p, j
Init == x = a /\ p \in 1..8192 /\ j = 0
New == j = 0 /\ p < 8192 /\ x' = a /\ p' = p /\ j' \in 1..18
Copy == j = 0 /\ p = 8192 /\ x' = b /\ p' = 7000 /\ j' = 1
Stay == j > 0 /\ UNCHANGED <<x, p, j>>
Next == New \/ Copy \/ Stay
First == x = a
Second == ~(p = 8191 /\ j = 18)
Third == ~(p = 3000 /\ j = 1)
Perms == Permutations({a, b})
====
