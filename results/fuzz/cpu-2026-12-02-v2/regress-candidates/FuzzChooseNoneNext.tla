---- MODULE FuzzChooseNoneNext ----
\* F5 in an action: no element of {x > 5} is TRUE, so the \E domain has no
\* value and TLC fails evaluating Next in the initial state (exit 75).
\* warpspec passes with 3 distinct states
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == \E p \in {CHOOSE b \in {x > 5} : b} : x < 2 /\ x' = x + 1
Inv == TRUE
====
