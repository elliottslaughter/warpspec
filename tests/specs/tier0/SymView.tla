---- MODULE SymView ----
EXTENDS Naturals, TLC
CONSTANTS p1, p2, N
VARIABLES q, x
Sym == Permutations({p1, p2})
Snapshot == <<q, x>>
Init == q = p1 /\ x = 0
Next == x < N /\ x' = x + 1 /\ UNCHANGED q
TypeOK == q \in {p1, p2} /\ x \in 0..N
====
