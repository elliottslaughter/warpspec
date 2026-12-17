---- MODULE RankWaitEarly ----
\* The first block breaks Second and overflows the table. A waiting state precedes its late copy, which breaks First.
EXTENDS Naturals, TLC
CONSTANTS a, b
VARIABLES x, p, j
Init == x = a /\ p \in 1..8192 /\ j = 0
New == j = 0 /\ p < 8192 /\ x' = a /\ p' = p /\ j' \in 1..(IF p <= 1024 THEN 64 ELSE 16)
Copy == j = 0 /\ p = 8192 /\ x' = b /\ p' = 1000 /\ j' = 1
Stay == j > 0 /\ UNCHANGED <<x, p, j>>
Next == New \/ Copy \/ Stay
First == x = a
Second == ~(p = 1 /\ j = 1)
TypeOK == x \in {a, b} /\ p \in 1..8192 /\ j \in 0..64
Perms == Permutations({a, b})
====
