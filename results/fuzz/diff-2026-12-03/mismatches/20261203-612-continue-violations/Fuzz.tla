---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, f3
vars == <<f1, f3>>
TypeOK == (f1 \in [1..1 -> 0..0]) /\ (f3 \in [1..1 -> 0..0])
Init == (f1 = [k \in (1..1) |-> 0]) /\ (f3 = [k \in (1..1) |-> (-1)])
A2 == UNCHANGED <<f1, f3>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (f1 = f3)
Inv2 == ((f3 = f3) /\ FALSE)
====
