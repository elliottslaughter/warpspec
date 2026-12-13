---- MODULE RankWaitWide ----
\* Init's 61,440 states fill 60 blocks of the plain search. Each has 3 successors but the last
\* two, whose one each come from CopyMid and CopyLate, and Dead's, which has none. The first,
\* (a, 1, 1), breaks Third. In blocks 29 to 33, (a, 30000, 1) holds every invariant,
\* (a, 32000, 2) breaks Third again, and (a, 34000, 3) breaks Second; in the last block their
\* copies (b, 32000, 2) and (b, 30000, 1) break First. Under the SYMMETRY each copy comes 28 or 30
\* blocks after its orbit's state, so it is never checked and the level reports Second; without
\* the SYMMETRY the copies are states of their own and the level reports First. With Dead the
\* state p = Dead in block 32 has no successor, and the level reports the deadlock. From a table
\* of 2^17 slots on three workers, the level's first pass ends after three or four blocks with
\* nothing waiting, and the table is full from about block 22 on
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
