---- MODULE InferredWideReach ----
EXTENDS Naturals
VARIABLES x, s
Init == x = 2047 /\ s = {}
AddS == /\ s = {}
        /\ \/ s' = {[a |-> x, b |-> 0]}
           \/ s' = {[a |-> x + 2048, b |-> 0]}
        /\ UNCHANGED x
Step == x' = x + 1 /\ UNCHANGED s
Next == AddS \/ Step
Inv == x \in 0..2047
====
