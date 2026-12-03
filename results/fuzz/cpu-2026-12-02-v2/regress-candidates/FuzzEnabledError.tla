---- MODULE FuzzEnabledError ----
\* F8: <<TRUE, FALSE>>[0] is an error, so TLC fails evaluating Inv in the
\* initial state (exit 75, "Attempted to access index 0 of tuple"). warpspec
\* reports Inv violated (exit 12); without ENABLED it reports the error (76)
EXTENDS Naturals
VARIABLE step
Init == step = 0
Next == step < 2 /\ step' = step + 1
Inv == ENABLED (<<TRUE, FALSE>>[step])
====
