---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s2, f3
vars == <<s2, f3>>
TypeOK == (s2 \in Seq((-1)..(-1))) /\ (Len(s2) <= 1) /\ (f3 \in [1..2 -> (-1)..(-1)])
Init == (s2 = <<>>) /\ (f3 = [q1 \in (1..2) |-> (-1)])
A2 == UNCHANGED <<s2, f3>>
Next == A2
Spec == Init /\ [][Next]_vars
Inv1 == (f3 = [k \in (1..2) |-> 0])
Inv2 == (0 > Len(s2))
====
