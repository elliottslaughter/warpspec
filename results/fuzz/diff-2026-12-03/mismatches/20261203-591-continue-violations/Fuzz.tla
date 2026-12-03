---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1, f2
vars == <<f1, f2>>
TypeOK == (f1 \in [1..2 -> (-2)..(-2)]) /\ (f2 \in [1..2 -> 0..0])
Init == (f1 = [k \in (1..2) |-> 0]) /\ (f2 = [k \in (1..2) |-> 0])
A1 == UNCHANGED <<f1, f2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (f1 # f1)
Inv2 == ((f2 = f2) /\ FALSE)
====
