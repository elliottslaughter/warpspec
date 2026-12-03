---- MODULE FuzzPropInitExit ----
\* F9: a state-predicate PROPERTY false in the initial state. TLC reports
\* "Property Prop is violated by the initial state" with exit 13; warpspec
\* reports the same violation with exit 12
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Spec == Init /\ [][Next]_x
Prop == x = 1
====
