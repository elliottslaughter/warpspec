---- MODULE RankOverflow ----
\* Overflow precedes a deadlock at p = 2. The last parent copies three passing states.
\* Under symmetry or view their keys are in the table, waiting from the first
\* block, and first seen while ranking, respectively.
EXTENDS Naturals, TLC
CONSTANTS a, b
VARIABLES x, p, j, y
Init == x = a /\ p \in 1..5000 /\ j = 0 /\ y = 0
Over == p = 1 /\ y' = 1000 /\ j' = 1 /\ UNCHANGED <<x, p>>
Fill == p > 2 /\ p < 5000 /\ j' \in 1..(IF p <= 1024 THEN 16 ELSE 8)
        /\ UNCHANGED <<x, p, y>>
Copy == p = 5000 /\ x' = b /\ p' \in {3, 1000, 4000} /\ j' = 1 /\ y' = 0
Next == IF j = 0 THEN Over \/ Fill \/ Copy ELSE UNCHANGED <<x, p, j, y>>
Late == ~(p = 4999 /\ j = 1)
Original == x = a
Perms == Permutations({a, b})
View == <<p, j, y>>
====
