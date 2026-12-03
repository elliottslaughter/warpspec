---- MODULE Safety ----
\* Inv fails at x = 2, which TLC reports with exit status 12. Not `x < 2`,
\* so this fixture tests a pure invariant violation independent of range bounds
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == x # 2
====
