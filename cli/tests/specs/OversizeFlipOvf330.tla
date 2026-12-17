---- MODULE OversizeFlipOvf330 ----
EXTENDS Naturals
VARIABLES x, s, c
Init == x = 0 /\ s = {} /\ c = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {[a |-> x, b |-> 0]}
           \/ s' = s \cup {[a |-> x + 2500, b |-> 0]}
        /\ UNCHANGED <<x, c>>
Bump == /\ \E m \in s : /\ m.b < 2
                        /\ s' = s \cup {[a |-> m.a, b |-> m.b + 1]}
        /\ UNCHANGED <<x, c>>
AddC == c = {} /\ c' = {<<1, 0>>} /\ UNCHANGED <<x, s>>
DelC == \E <<d, v>> \in c : d = 1 /\ c' = c \ {<<d, v>>} /\ UNCHANGED <<x, s>>
Next == Grow \/ Bump \/ AddC \/ DelC
Inv == x \in 0..2499 /\ c \subseteq ({1, 2} \X (0..330))
====
