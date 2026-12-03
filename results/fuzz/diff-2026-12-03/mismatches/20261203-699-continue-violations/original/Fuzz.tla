---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES i1, r2
vars == <<i1, r2>>
LOCAL D1(a1) == ((\A q1 \in (1..1) : (q1 = 0)) /\ (4 \in (1..2)))
TypeOK == (i1 \in (-15)..13) /\ (r2 \in [a : (-12)..14, b : BOOLEAN])
Bounds == (i1 \in (-3)..1) /\ (r2 \in [a : 0..2, b : BOOLEAN])
Init == (i1 \in (0..0)) /\ (r2 = [a |-> 0, b |-> TRUE])
A1 == (i1' = i1) /\ (r2' = [a |-> i1, b |-> (~r2.b)])
A2 == (i1' = (IF (Len(<<1>>) >= 1) THEN <<1>>[1] ELSE (-3))) /\ UNCHANGED <<r2>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ([r2 EXCEPT !.b = ((-3) = 2)] = [r2 EXCEPT !.b = (1 >= i1)])
Inv2 == (\E q2 \in (1..3) : (r2 # r2))
ACon1 == ((IF (4 # i1) THEN i1 ELSE i1') = 2)
====
