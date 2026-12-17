---- MODULE TwoWideSame ----
EXTENDS Naturals
VARIABLES x, k, a, b
Init == x = 0 /\ k = 0 /\ a = {} /\ b = {}
GrowA == /\ a = {}
         /\ \/ a' = {[p |-> x, q |-> 0]}
            \/ a' = {[p |-> x + 2500, q |-> 0]}
         /\ UNCHANGED <<x, k, b>>
BumpA == /\ \E m \in a : /\ m.q < 2
                         /\ a' = a \cup {[p |-> m.p, q |-> m.q + 1]}
         /\ UNCHANGED <<x, k, b>>
SendB == /\ k < 1 /\ k' = k + 1
         /\ \E d \in {1, 2} : b' = b \cup {<<d, x>>}
         /\ UNCHANGED <<x, a>>
RecvB == \E <<d, v>> \in b : d = 1 /\ b' = b \ {<<d, v>>} /\ UNCHANGED <<x, k, a>>
Next == GrowA \/ BumpA \/ SendB \/ RecvB
Inv == x \in 0..2499 /\ k \in 0..1
====
