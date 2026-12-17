---- MODULE RankWait ----
\* The first successor breaks Third. A late copy breaks First but shares an orbit or view with a passing state that found no room.
EXTENDS Naturals, TLC
CONSTANTS a, b
VARIABLES x, p, j
Init == x = a /\ p \in 1..8192 /\ j = 0
New == j = 0 /\ p < 8192 /\ x' = a /\ p' = p /\ j' \in 1..16
Copy == j = 0 /\ p = 8192 /\ x' = b /\ p' = 6000 /\ j' = 1
Stay == j > 0 /\ UNCHANGED <<x, p, j>>
Next == New \/ Copy \/ Stay
First == x = a
Second == ~(p = 8191 /\ j = 16)
Third == ~(p = 1 /\ j = 1)
Perms == Permutations({a, b})
View == <<p, j>>
====
