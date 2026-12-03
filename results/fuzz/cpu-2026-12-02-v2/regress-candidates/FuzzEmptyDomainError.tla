---- MODULE FuzzEmptyDomainError ----
\* F7: the CASE that computes the \E domain has no true arm, so TLC fails
\* evaluating Next (exit 75). warpspec treats the domain as empty and passes
\* with 1 distinct state; a domain that comes out non-empty errors correctly
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == \E p \in (CASE 1 > 1 -> {}) : x' = x
Inv == TRUE
====
