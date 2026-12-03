---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, f2
vars == <<r1, f2>>
TypeOK == (r1 \in [a : (-2)..(-2), b : BOOLEAN]) /\ (f2 \in [1..1 -> 0..0])
Init == (r1 = [a |-> (-1), b |-> FALSE]) /\ (f2 = [q1 \in (1..1) |-> 0])
A1 == UNCHANGED <<r1, f2>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((f2 = f2) /\ FALSE)
Inv2 == (r1.a >= 0)
====
