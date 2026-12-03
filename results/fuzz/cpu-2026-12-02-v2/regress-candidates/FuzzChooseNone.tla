---- MODULE FuzzChooseNone ----
\* F5: at x = 1 no element of {x < 1} is TRUE, so the CHOOSE in Inv has no
\* value and TLC fails evaluating the invariant (exit 76). warpspec gives the
\* CHOOSE some value and passes with 3 distinct states
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x < 2 /\ x' = x + 1
Inv == CHOOSE b \in {x < 1} : b
====
