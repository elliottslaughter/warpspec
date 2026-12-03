---- MODULE FuzzParamLabel ----
\* F2, a refusal: TLC passes with 1 distinct state; warpspec's parser rejects
\* the parameterized label lbl(q) :: e ("expected `)`") and stops
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == \A q \in {1} : (lbl(q) :: x >= 0)
====
