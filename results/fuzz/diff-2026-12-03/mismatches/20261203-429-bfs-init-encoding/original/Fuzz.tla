---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
TypeOK == (r1 \in [a : (-12)..13, b : BOOLEAN])
Bounds == (r1 \in [a : 0..1, b : BOOLEAN])
Init == (r1 = [a |-> 1, b |-> FALSE])
A1 == (0 <= r1.a) /\ ((-3) = (-3)) /\ UNCHANGED <<r1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((r1.a >= 2) /\ (\A q1 \in ((-1)..1) : r1.b))
Inv2 == ([r1 EXCEPT !.b = (r1.a >= (-2))] # (IF ((-3) # 2) THEN r1 ELSE r1))
====
