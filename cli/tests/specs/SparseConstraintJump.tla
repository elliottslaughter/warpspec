---- MODULE SparseConstraintJump ----
\* A CONSTRAINT Cardinality(s) <= 1 leaves room for two members, so a step to three must
\* stop the run rather than prune a successor no invariant was checked on
EXTENDS Naturals, FiniteSets
VARIABLE s
Init == s = {}
Next == s' = {1, 2, 3}
TypeOK == s \subseteq 0..9999
Bound == Cardinality(s) <= 1
====
