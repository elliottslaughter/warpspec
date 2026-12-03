---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f1
vars == <<f1>>
TypeOK == (f1 \in [1..2 -> (-2)..(-2)])
Init == (f1 = [q1 \in (1..2) |-> (-1)])
A1 == UNCHANGED <<f1>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (\E q2 \in (DOMAIN f1) : FALSE)
Inv2 == (0 = f1[1])
====
