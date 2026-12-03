---- MODULE Liveness ----
\* Without fairness the counter may stutter at 0 forever, so <>(x = 3) fails
\* (TLC exit status 13)
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == TRUE
Prop == <>(x = 3)
====
