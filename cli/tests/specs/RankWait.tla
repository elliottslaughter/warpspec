---- MODULE RankWait ----
\* Init's 8,192 states fill eight blocks of the plain search; each but the last has 16
\* successors, and the last one, from Copy. The first, (a, 1, 1), breaks Third. Near the level's
\* end (a, 8191, 16) breaks Second, and the very last, (b, 6000, 1), breaks First: under the
\* SYMMETRY it is a copy of (a, 6000, 1), reached long before, so it is never checked and the
\* level reports Second; without the SYMMETRY it is a state of its own and the level reports
\* First. On one thread from a table of 2^16 slots, the level's first pass ends past half load
\* after two blocks, with Third failed and no state waiting, and the rest of the level finds the
\* table full: (a, 6000, 1), (a, 8191, 16) and the copy all find no room. Under the VIEW
\* (RankWaitView.cfg) the copy shares its view with (a, 6000, 1) as under the SYMMETRY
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
