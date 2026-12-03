---- MODULE Refused ----
\* An invariant through TLC's RandomElement, which warpspec's generator refuses, so the
\* adapter reports a refusal; TLC passes with 4 distinct states
EXTENDS Integers, TLC
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == RandomElement({x}) >= 0
====
