---- MODULE Counter ----
\* Counts to 3 and stops; FuzzTLA turns deadlock checking off, so this passes
\* with 4 distinct and 4 generated states, as TLC reports
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == x \in 0..3
====
