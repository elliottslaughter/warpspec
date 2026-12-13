---- MODULE RankWaitHot ----
\* RankWait with its early failure past the compact set's first pass: Third fails at
\* (a, 3000, 1), in the third block, and the copy (b, 7000, 1) of (a, 7000, 1), in the seventh,
\* breaks First. From a table of 2^16 slots that moves its keys to the compact set at half load,
\* the level's first pass ends after two blocks and moves them; the second ends after two more,
\* past Third, and the rest of the level finds the table full, looking in the set first
EXTENDS Naturals, TLC
CONSTANTS a, b
VARIABLES x, p, j
Init == x = a /\ p \in 1..8192 /\ j = 0
New == j = 0 /\ p < 8192 /\ x' = a /\ p' = p /\ j' \in 1..16
Copy == j = 0 /\ p = 8192 /\ x' = b /\ p' = 7000 /\ j' = 1
Stay == j > 0 /\ UNCHANGED <<x, p, j>>
Next == New \/ Copy \/ Stay
First == x = a
Second == ~(p = 8191 /\ j = 16)
Third == ~(p = 3000 /\ j = 1)
Perms == Permutations({a, b})
====
