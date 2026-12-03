---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, f2, f3
vars == <<s1, f2, f3>>
TypeOK == (s1 \in Seq(0..3)) /\ (Len(s1) <= 1) /\ (f2 \in [1..2 -> 0..2]) /\ (f3 \in [1..2 -> 0..0])
Init == (s1 = <<>>) /\ (f2 = [k \in (1..2) |-> 0]) /\ (f3 = [k \in (1..2) |-> 0])
A1 == (s1' = <<>>) /\ (f2' = f3) /\ UNCHANGED <<f3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == (Len(s1) \in (1..0))
Inv2 == (~(f2[1] # 1))
====
