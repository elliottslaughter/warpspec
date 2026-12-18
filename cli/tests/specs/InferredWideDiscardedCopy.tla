---- MODULE InferredWideDiscardedCopy ----
EXTENDS Naturals, FiniteSets
CONSTANTS NONE, OK
VARIABLES x, y, k, b1, b2, s, t
Init == x = 0 /\ y = 0 /\ k = 0 /\ b1 = 0 /\ b2 = 0 /\ s = {} /\ t = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {<<x, 0>>}
           \/ s' = s \cup {<<x + 2500, 0>>}
        /\ UNCHANGED <<x, y, k, b1, b2, t>>
CopyT == b1 = NONE /\ t = {} /\ t' = s /\ UNCHANGED <<x, y, k, b1, b2, s>>
StepB1 == k = 1 /\ (b1' = NONE \/ b1' = y) /\ UNCHANGED <<x, y, k, b2, s, t>>
StepB2 == b2 = 0 /\ b2' = OK /\ UNCHANGED <<x, y, k, b1, s, t>>
TakeT == b2 = OK /\ \E <<d, v>> \in t : v = 0 /\ t' = t \ {<<d, v>>} /\ UNCHANGED <<x, y, k, b1, b2, s>>
Next == Grow \/ CopyT \/ StepB1 \/ StepB2 \/ TakeT
Inv == x \in 0..2499 /\ y \in 0..100000 /\ k \in 0..1 /\ Cardinality(s) <= 1
====
