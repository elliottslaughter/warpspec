---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES b1, r2
vars == <<b1, r2>>
LOCAL D1(a1) == (4 \in ((-2)..(-1)))
TypeOK == (b1 \in BOOLEAN) /\ (r2 \in [a : (-13)..14, b : BOOLEAN])
Bounds == (b1 \in BOOLEAN) /\ (r2 \in [a : (-1)..2, b : BOOLEAN])
Init == (b1 \in BOOLEAN) /\ (r2 = [a |-> 0, b |-> FALSE])
A1 == (r2' = r2) /\ UNCHANGED <<b1>>
A2 == ([r2 EXCEPT !.b = b1] = [r2 EXCEPT !.b = r2.b]) /\ (r2' = [r2 EXCEPT !.a = (r2.a + (-1))]) /\ UNCHANGED <<b1>>
A3(p) == ((p # p) /\ (r2 # r2)) /\ ((IF (Len(<<(-1)>>) >= 1) THEN <<(-1)>>[1] ELSE (-4)) <= r2.a) /\ (b1' = ((-3) > p)) /\ (r2' = [r2 EXCEPT !.b = ((0 > 2) => (p >= (-2)))])
Next == A1 \/ A2 \/ (\E p \in 0..0 : A3(p))
Spec == Init /\ [][Next]_vars
Inv1 == ((-2) > r2.a)
Inv2 == b1
====
