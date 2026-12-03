---- MODULE FuzzPropBoxBoxExit ----
\* F9: a PROPERTY [][]P that fails. TLC reports "Temporal property Prop was
\* violated" with exit 12; warpspec reports the same violation with exit 13
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Spec == Init /\ [][Next]_x
Prop == [][](x = 1)
====
