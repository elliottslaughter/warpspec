---- MODULE RankWaitEarly ----
\* RankWait with a first block that overflows the table: on one thread from a table of 2^16
\* slots, the first block's 1,024 states have 64 successors each, (a, 1, 1) among the first
\* breaks Second, and the last eighth or so find no room, (a, 1000, 1) among them, and wait as
\* the level's pass ends. The rest of the level only ranks its errors and finds the table full.
\* The very last state, (b, 1000, 1) from Copy, breaks First: under the SYMMETRY it is a copy of
\* (a, 1000, 1), which waited first, so it never counts and the level reports Second;
\* without the SYMMETRY the level reports First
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
