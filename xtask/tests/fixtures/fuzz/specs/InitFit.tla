---- MODULE InitFit ----
\* TLC reports Inv violated in the initial state (exit 12). warpspec used to tighten x's
\* range to 0..1 from Inv, so Init's own value fell outside the encoding and generation
\* stopped (fuzz finding F1); it must report the violation TLC does
EXTENDS Naturals
VARIABLE x
Init == x = 5
Next == x' = x
Spec == Init /\ [][Next]_x
Inv == x < 2
====
