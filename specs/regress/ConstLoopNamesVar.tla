---- MODULE ConstLoopNamesVar ----
\* As ConstLoopNames, but the \E's domain reads a variable: DOMAIN f, which the generator
\* folds to the constant set Big, f's domain being fixed. TLC splits Next at an \E only where
\* it computes the domain with no state, and reading f throws there, so the \E stays one
\* action, named for Next around it, as unrolled; the loop over the seeded set (the model has
\* an arena: q holds Seq(Seq(Nat))) names its steps the same way, not C
EXTENDS Naturals, Sequences
VARIABLES q, f, z
Big == {i * 1 : i \in 1..70}
Init == q = << >> /\ f = [i \in Big |-> 0] /\ z = 0
C(i) == i % 11 = 4 /\ z' = i /\ UNCHANGED <<q, f>>
Grow == Len(q) < 1 /\ q' = Append(q, <<0>>) /\ UNCHANGED <<f, z>>
Next == Grow \/ (\E i \in DOMAIN f : C(i))
TypeOK == q \in Seq(Seq(Nat)) /\ z \in 0..70
Apart == ~(z # 0 /\ Len(q) # 0)
====
