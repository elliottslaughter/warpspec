---- MODULE ContinueLosesDeadlock ----
\* Under --continue the search with s a sparse set reaches a deadlock (StepB) at depth 2 and then
\* an encoding overflow at Bump at depth 3; TLC's -continue stops at the deadlock (exit 11). Held as
\* handles, s makes t handles too (CopyT), Take does not generate over them, b loses its enum and
\* StepB overflows at depth 1, so a retry must not replace the first search's deadlock
EXTENDS Naturals
CONSTANTS OK
VARIABLES x, k, b, s, t
Init == x = 0 /\ k = 0 /\ b = 0 /\ s = {} /\ t = {}
Grow == /\ b = 0 /\ s = {}
        /\ \/ s' = s \cup {<<x, 0>>}
           \/ s' = s \cup {<<x + 2500, 0>>}
        /\ UNCHANGED <<x, k, b, t>>
CopyT == b = 0 /\ k = 0 /\ t = {} /\ t' = s /\ UNCHANGED <<x, k, b, s>>
StepB == b = 0 /\ s = {} /\ k = 0 /\ b' = OK /\ UNCHANGED <<x, k, s, t>>
Take == b = OK /\ \E <<d, v>> \in t : v = 0 /\ t' = t \ {<<d, v>>} /\ UNCHANGED <<x, k, b, s>>
Stage == b = 0 /\ s /= {} /\ k = 0 /\ k' = 1 /\ UNCHANGED <<x, b, s, t>>
Bump == b = 0 /\ k = 1 /\ \E m \in s : m[2] < 1 /\ s' = s \cup {<<m[1], m[2] + 1>>} /\ UNCHANGED <<x, k, b, t>>
Next == Grow \/ CopyT \/ StepB \/ Take \/ Stage \/ Bump
Inv == x \in 0..2499 /\ k \in 0..1 /\ t \subseteq ((0..4999) \X {0})
====
