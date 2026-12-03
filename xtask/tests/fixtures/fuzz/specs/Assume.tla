---- MODULE Assume ----
\* A false assumption, TLC's exit status 10
EXTENDS Integers
VARIABLE x
ASSUME 1 > 2
Init == x = 0
Next == x' = x
Spec == Init /\ [][Next]_x
Inv == TRUE
====
