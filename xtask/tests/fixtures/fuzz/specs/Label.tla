---- MODULE Label ----
\* A label with a parameter (`l(q) :: e`), which FuzzTLA generates; warpspec and TLC
\* both pass with 4 distinct states
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == \A q \in {1} : (lbl(q) :: x >= 0)
====
