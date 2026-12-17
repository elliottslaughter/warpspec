---- MODULE InferredWideProbeHeld ----
EXTENDS Naturals
CONSTANTS OK
VARIABLES x, b, s
Init == x = 0 /\ b = 0 /\ s = {}
Grow == /\ s = {}
        /\ \/ s' = {<<x, 0>>}
           \/ s' = {<<x + 2500, 0>>}
        /\ UNCHANGED <<x, b>>
StepB == b = 0 /\ b' = OK /\ UNCHANGED <<x, s>>
Take == b = OK /\ \E <<d, v>> \in s : v = 0 /\ s' = s \ {<<d, v>>} /\ UNCHANGED <<x, b>>
Next == Grow \/ StepB \/ Take
Inv == x \in 0..2499
====
