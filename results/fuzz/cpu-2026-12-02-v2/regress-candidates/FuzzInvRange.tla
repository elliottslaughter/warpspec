---- MODULE FuzzInvRange ----
\* F1: TLC reports Inv violated at x = 2 (exit 12). warpspec tightens x's
\* encoding range from the bound in Inv, so the violating successor falls
\* outside the encoding and the check stops with encoding_overflow (75)
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == x < 2
====
