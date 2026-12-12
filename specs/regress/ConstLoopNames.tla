---- MODULE ConstLoopNames ----
\* An \E over a constant set of more than 64 members, in a model with an arena (q holds
\* Seq(Seq(Nat))), is one loop over the seeded set. TLC splits Next at it, so each step is
\* named for the action it took, as it is when the members unroll: A or B where the body
\* forks into both, which then unroll as a slot can be one action only, and C where the
\* body calls C alone and stays a loop. Traces and -coverage name them as TLC does
EXTENDS Naturals, Sequences
VARIABLES q, x, y, z
Big == {i * 1 : i \in 1..70}
Init == q = << >> /\ x = 0 /\ y = 0 /\ z = 0
A(i) == i % 7 = 3 /\ x' = i /\ UNCHANGED <<q, y, z>>
B(i) == i % 7 = 2 /\ y' = i /\ UNCHANGED <<q, x, z>>
C(i) == i % 11 = 4 /\ z' = i /\ UNCHANGED <<q, x, y>>
Grow == Len(q) < 1 /\ q' = Append(q, <<0>>) /\ UNCHANGED <<x, y, z>>
Next == Grow \/ (\E i \in Big : A(i) \/ B(i)) \/ (\E i \in Big : C(i))
TypeOK == q \in Seq(Seq(Nat)) /\ x \in 0..70 /\ y \in 0..70 /\ z \in 0..70
Apart == ~(x # 0 /\ y # 0 /\ z # 0)
====
