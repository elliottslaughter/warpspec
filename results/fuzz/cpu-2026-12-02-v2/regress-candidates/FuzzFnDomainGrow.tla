---- MODULE FuzzFnDomainGrow ----
\* F3, function form: f's domain comes from Init alone, so the wider domain
\* Next builds is outside the encoding. TLC passes with 2 distinct states;
\* warpspec stops with encoding_overflow (75)
VARIABLE f
Init == f = [b \in {TRUE} |-> TRUE]
Next == f = [b \in {TRUE} |-> TRUE] /\ f' = [b \in BOOLEAN |-> FALSE]
Inv == TRUE
====
