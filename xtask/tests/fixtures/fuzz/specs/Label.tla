---- MODULE Label ----
\* A label with a parameter (`l(q) :: e`), which FuzzTLA generates and
\* warpspec's parser rejects, so the adapter reports a refusal; TLC passes
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == \A q \in {1} : (lbl(q) :: x >= 0)
====
