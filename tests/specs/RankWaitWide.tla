---- MODULE RankWaitWide ----
\* Third fails first. Two late copies break First. Their representatives pass or fail Third. With Dead a later parent deadlocks.
EXTENDS Naturals, TLC
CONSTANTS a, b, Dead
VARIABLES x, p, j
Init == x = a /\ p \in 1..61440 /\ j = 0
New == j = 0 /\ p < 61439 /\ p # Dead /\ x' = a /\ p' = p /\ j' \in 1..3
CopyMid == j = 0 /\ p = 61439 /\ x' = b /\ p' = 32000 /\ j' = 2
CopyLate == j = 0 /\ p = 61440 /\ x' = b /\ p' = 30000 /\ j' = 1
Stay == j > 0 /\ UNCHANGED <<x, p, j>>
Next == New \/ CopyMid \/ CopyLate \/ Stay
First == x = a
Second == ~(p = 34000 /\ j = 3)
Third == ~(p = 1 /\ j = 1) /\ ~(p = 32000 /\ j = 2)
Perms == Permutations({a, b})
====
