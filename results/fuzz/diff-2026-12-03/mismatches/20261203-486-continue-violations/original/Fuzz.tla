---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES r1, b2, b3
vars == <<r1, b2, b3>>
D1(a1) == a1
D2(a2) == (D1(r1.a) * (-3))
TypeOK == (r1 \in [a : (-14)..12, b : BOOLEAN]) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Bounds == (r1 \in [a : (-2)..0, b : BOOLEAN]) /\ (b2 \in BOOLEAN) /\ (b3 \in BOOLEAN)
Init == (r1 = [a |-> (-2), b |-> TRUE]) /\ (b2 = FALSE) /\ (b3 = TRUE)
A1(p) == (r1' = (IF (r1 # r1) THEN (IF b2 THEN r1 ELSE r1) ELSE [r1 EXCEPT !.b = r1.b])) /\ (b2' = ((-2) > 4)) /\ (b3' = (~(\A q1 \in (1..1) : (q1 # p))))
Next == (\E p \in 0..0 : A1(p))
Spec == Init /\ [][Next]_vars
Inv1 == (\E q2 \in ((-3)..(-1)) : (r1 # r1))
Inv2 == ((r1.a - 2) \in (1..1))
ACon1 == ((b3' = b3') /\ (3 >= r1.a))
====
