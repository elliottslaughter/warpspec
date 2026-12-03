---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f2
vars == <<f2>>
TypeOK == (f2 \in [1..1 -> 0..0])
Init == (f2 = [k \in (1..1) |-> 0])
A3 == UNCHANGED <<f2>>
Next == A3
Spec == Init /\ [][Next]_vars
Inv1 == (f2[1] \in (0..(-1)))
Inv2 == (\E q4 \in (DOMAIN f2) : FALSE)
====
