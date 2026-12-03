---- MODULE InvError ----
\* The CASE in Inv has no true arm once x = 2: an invariant whose evaluation fails, which
\* TLC reports with exit status 76
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == CASE x < 2 -> TRUE
====
