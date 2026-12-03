---- MODULE FuzzEvalOrder ----
\* F4, evaluation order only: v = FALSE leaves the CASE with no true arm and
\* v = TRUE violates Inv. TLC reports the CASE error (exit 75), warpspec the
\* violation (exit 12). Both are real; they differ in which state comes first
VARIABLE v
Init == v \in {TRUE, FALSE}
Next == v' = v
Inv == CASE v -> FALSE
====
