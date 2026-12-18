---- MODULE InferredWideIntegerRoom ----
EXTENDS Naturals
VARIABLES x, n, s, t
Init == x = 0 /\ n = 0 /\ s = {} /\ t = {}
StepN == n < 5 /\ n' = n + 1 /\ UNCHANGED <<x, s, t>>
Grow == /\ s = {}
        /\ \/ s' = {[p |-> x, q |-> 0]}
           \/ s' = {[p |-> x + 2500, q |-> 0]}
        /\ UNCHANGED <<x, n, t>>
Bump == /\ \E m \in s : /\ m.q < 2
                        /\ s' = s \cup {[p |-> m.p, q |-> m.q + 1]}
        /\ UNCHANGED <<x, n, t>>
CopyT == n = 100 /\ t = {} /\ t' = s /\ UNCHANGED <<x, n, s>>
Next == StepN \/ Grow \/ Bump \/ CopyT
Inv == x \in 0..2499 /\ n \in Nat
====
