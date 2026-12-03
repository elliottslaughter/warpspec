---- MODULE NegIfSum ----
EXTENDS Integers
VARIABLES x, b
Init == x \in 0..2 /\ b = FALSE
Next == UNCHANGED <<x, b>>
\* b is FALSE, so the sum is -3 in every state: Inv fails and Exact holds
Inv == 0 < (-1) + (IF b THEN x ELSE -2)
Exact == (-1) + (IF b THEN x ELSE -2) = -3
====
