---- MODULE InferredWideCopyProbe ----
EXTENDS Naturals
CONSTANTS NONE, OK
VARIABLES x, y, k, a, b, s, t
Init == x = 0 /\ y = 0 /\ k = 0 /\ a = 0 /\ b = 0 /\ s = {} /\ t = {}
Grow == /\ s = {}
        /\ \/ s' = {[p |-> x, q |-> 0]}
           \/ s' = {[p |-> x + 2500, q |-> 0]}
        /\ UNCHANGED <<x, y, k, a, b, t>>
Bump == /\ \E m \in s : /\ m.q < 2
                        /\ s' = s \cup {[p |-> m.p, q |-> m.q + 1]}
        /\ UNCHANGED <<x, y, k, a, b, t>>
StepA == k = 1 /\ (a' = NONE \/ a' = y) /\ UNCHANGED <<x, y, k, b, s, t>>
StepB == b = 0 /\ b' = OK /\ UNCHANGED <<x, y, k, a, s, t>>
CopyT == b = OK /\ t = {} /\ t' = s /\ UNCHANGED <<x, y, k, a, b, s>>
Next == Grow \/ Bump \/ StepA \/ StepB \/ CopyT
Inv == x \in 0..2499 /\ y \in 0..100000 /\ k \in 0..1
====
