---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
LOCAL D1(a1) == (~(f1[2] < a1))
TypeOK == (f1 \in [1..2 -> (-13)..14])
Bounds == (f1 \in [1..2 -> (-1)..2])
Init == (f1 = [q1 \in (1..2) |-> 0])
A1 == UNCHANGED <<f1>>
A2 == UNCHANGED <<f1>>
Next == A1 \/ A2
Spec == Init /\ [][Next]_vars
Inv1 == ((f1 = f1) /\ D1((2 * 3)))
Inv2 == ((f1 = f1) /\ ((-2) >= 3))
====
