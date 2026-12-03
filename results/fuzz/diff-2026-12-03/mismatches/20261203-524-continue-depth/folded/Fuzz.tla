---- MODULE Fuzz ----
EXTENDS Integers, Sequences, FiniteSets, TLC
VARIABLES f3
vars == <<f3>>
TypeOK == (f3 \in [1..1 -> 0..1])
Bounds == (f3 \in [1..1 -> 0..1])
Init == (f3 = [k \in (1..1) |-> 1])
A2 == (f3' = [q2 \in (1..1) |-> (1 \div (-3))])
Next == A2
Spec == Init /\ [][Next]_vars
FoldInit == Init /\ Bounds
FoldNext == Next /\ (Bounds)'
FoldSpec == FoldInit /\ [][FoldNext]_vars
====
