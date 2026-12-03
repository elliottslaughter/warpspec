---- MODULE Safety ----
\* Inv fails at x = 2, which TLC reports with exit status 12. Not `x < 2`:
\* warpspec takes an encoding bound from that form (results/fuzz/README.md, F1)
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == x # 2
====
