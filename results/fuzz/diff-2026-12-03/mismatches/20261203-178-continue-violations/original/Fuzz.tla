---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1
vars == <<r1>>
LOCAL D1(a1) == a1
TypeOK == (r1 \in [a : (-13)..14, b : BOOLEAN])
Bounds == (r1 \in [a : (-1)..2, b : BOOLEAN])
Init == (r1 = [a |-> (-1), b |-> TRUE])
A1(p) == ((IF (Len(<<1>>) >= 2) THEN <<1>>[2] ELSE (-2)) <= (0 + (-3))) /\ UNCHANGED <<r1>>
A2 == (4 = (-3)) /\ UNCHANGED <<r1>>
Next == (\E p \in 0..0 : A1(p)) \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ([a |-> (-2), b |-> (4 <= r1.a)] = (IF (r1.a # 1) THEN r1 ELSE r1))
Inv2 == (\A q1 \in ((-2)..(-2)) : (r1 # r1))
====
