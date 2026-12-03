---- MODULE FuzzInvRangeInit ----
\* F1 at Init: TLC reports Inv violated by the initial state (exit 12). warpspec
\* tightens x's encoding range to 0..1 from the bound in Inv, so Init's own value
\* falls outside the encoding and generation stops before the check runs
EXTENDS Naturals
VARIABLE x
Init == x = 5
Next == x' = x
Inv == x < 2
====
