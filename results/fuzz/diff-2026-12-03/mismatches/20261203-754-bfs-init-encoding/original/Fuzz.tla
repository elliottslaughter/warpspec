---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
TypeOK == (r1 \in [a : (-13)..12, b : BOOLEAN])
Bounds == (r1 \in [a : (-1)..0, b : BOOLEAN])
Init == (r1 = [a |-> 0, b |-> TRUE])
A1 == (r1 = [r1 EXCEPT !.a = 3]) /\ (r1' = r1)
A2 == (r1.a # (-1)) /\ (r1' = [r1 EXCEPT !.b = ((r1.a = (-1)) \/ ((-3) > r1.a))])
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == (r1.b => (r1 # r1))
Inv2 == (r1.a < (-1))
====
