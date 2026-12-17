---- MODULE InferredWideTwo ----
EXTENDS Naturals
VARIABLES x, k, gate, a, b
Init == x = 0 /\ k = 0 /\ gate = {} /\ a = {} /\ b = {}
Open == gate = {} /\ gate' = {1} /\ UNCHANGED <<x, k, a, b>>
GrowA == /\ \E g \in gate : /\ a = {}
                            /\ \/ a' = {[p |-> x, q |-> 0]}
                               \/ a' = {[p |-> x + 2500, q |-> 0]}
         /\ UNCHANGED <<x, k, gate, b>>
BumpA == /\ \E m \in a : /\ m.q < 2
                         /\ a' = a \cup {[p |-> m.p, q |-> m.q + 1]}
         /\ UNCHANGED <<x, k, gate, b>>
SendB == /\ k < 1 /\ k' = k + 1
         /\ \E d \in {1, 2} : b' = b \cup {<<d, x>>}
         /\ UNCHANGED <<x, gate, a>>
RecvB == \E <<d, v>> \in b : d = 1 /\ b' = b \ {<<d, v>>} /\ UNCHANGED <<x, k, gate, a>>
Next == Open \/ GrowA \/ BumpA \/ SendB \/ RecvB
Inv == x \in 0..2499 /\ k \in 0..1
====
