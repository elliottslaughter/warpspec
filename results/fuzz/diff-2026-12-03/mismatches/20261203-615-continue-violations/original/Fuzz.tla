---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES s1, f2, f3
vars == <<s1, f2, f3>>
D1(a1) == (-((-2) % 4))
TypeOK == (s1 \in Seq((-12)..15)) /\ (Len(s1) <= 1) /\ (f2 \in [1..2 -> (-13)..14]) /\ (f3 \in [1..2 -> (-14)..12])
Bounds == (s1 \in Seq(0..3)) /\ (Len(s1) <= 1) /\ (f2 \in [1..2 -> (-1)..2]) /\ (f3 \in [1..2 -> (-2)..0])
Init == (s1 = <<>>) /\ (f2 = [k \in (1..2) |-> 2]) /\ (f3 = [q1 \in (1..2) |-> (-2)])
A1 == (s1' = <<>>) /\ (f2' = f3) /\ UNCHANGED <<f3>>
Next == A1
Spec == Init /\ [][Next]_vars
Inv1 == ((Len(s1) * 3) \in (1..3))
Inv2 == (~(f2[1] # 1))
====
