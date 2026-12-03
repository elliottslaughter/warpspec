---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, i2
vars == <<r1, i2>>
TypeOK == (r1 \in [a : 0..0, b : BOOLEAN]) /\ (i2 \in (-1)..(-1))
Init == (r1 = [a |-> 1, b |-> TRUE]) /\ (i2 = (-1))
A2 == UNCHANGED <<r1, i2>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (r1.a = 0)
Inv2 == (0 = i2)
====
