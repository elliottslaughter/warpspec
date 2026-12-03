---- MODULE NegDiv ----
EXTENDS Integers
VARIABLES x, y, m
\* TLC floors x \div (-2), so x - y * (-2) is 0 or -1 and Inv holds;
\* a Euclidean quotient leaves x - y * (-2) at 1 for odd x
Init == x \in -3..3 /\ y = x \div (-2) /\ m = x % 3
Next == UNCHANGED <<x, y, m>>
Inv == (x - y * (-2)) <= 0
Inv2 == m \in 0..2
====
