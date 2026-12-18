---- MODULE InferredWideCoupledLeaves ----
EXTENDS Naturals, FiniteSets
CONSTANTS OK
VARIABLES x, b1, b2, s
Init == x = 0 /\ b1 \in {0, 10000} /\ b2 \in {0, 10000} /\ s = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {<<x, 0>>}
           \/ s' = s \cup {<<x + 2500, 0>>}
        /\ UNCHANGED <<x, b1, b2>>
StepB == b1 = 0 /\ b1' = OK /\ b2' = OK /\ UNCHANGED <<x, s>>
Swap == b1' = b2 /\ b2' = b1 /\ UNCHANGED <<x, s>>
Take == b1 = OK /\ b2 = OK /\ \E <<d, v>> \in s : v = 0 /\ s' = s \ {<<d, v>>} /\ UNCHANGED <<x, b1, b2>>
Next == Grow \/ StepB \/ Swap \/ Take
Inv == x \in 0..2499 /\ Cardinality(s) <= 1
====
