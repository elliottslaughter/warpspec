---- MODULE SymSingleton ----
\* Swapping a and b takes marker outside its packed type. Interned records preserve both images.
EXTENDS TLC, Naturals, Sequences
CONSTANTS a, b
VARIABLE q
P == {a,b}
Init == q = <<>>
TypeOK == q \in Seq([id : P, marker : {a}]) /\ Len(q) <= 1
Add(p) == q = <<>> /\ q' = <<[id |-> p, marker |-> a]>>
Clear == q # <<>> /\ q' = <<>>
Next == Clear \/ \E p \in P : Add(p)
Perms == Permutations(P)
====
