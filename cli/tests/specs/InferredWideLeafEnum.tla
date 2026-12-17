---- MODULE InferredWideLeafEnum ----
EXTENDS Naturals
CONSTANTS NONE, OK
VARIABLES x, y, k, a, b, gate, s
Init == x = 0 /\ y = 0 /\ k = 0 /\ a = 0 /\ b = 0 /\ gate = {} /\ s = {}
StepA == /\ k = 1 /\ (a' = NONE \/ a' = y)
         /\ UNCHANGED <<x, y, k, b, gate, s>>
StepB == /\ b = 0 /\ b' = OK /\ gate' = {1}
         /\ UNCHANGED <<x, y, k, a, s>>
StepS == /\ b = OK /\ \E g \in gate :
            \/ s' = s \cup {[p |-> x, q |-> 0]}
            \/ s' = s \cup {[p |-> x + 2500, q |-> 0]}
         /\ UNCHANGED <<x, y, k, a, b, gate>>
Next == StepA \/ StepB \/ StepS
Inv == x \in 0..2499 /\ y \in 0..100000 /\ k \in 0..1
====
