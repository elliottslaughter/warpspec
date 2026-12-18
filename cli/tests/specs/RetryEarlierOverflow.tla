---- MODULE RetryEarlierOverflow ----
\* c overflows the encoding in Inc at depth 32, with s a sparse set too wide for a bitset. The
\* retry overflows in StepB at depth 1 (see RetryInv76To75), so it is not kept. TLC finds no
\* error: 403 distinct states, 902 generated, depth 43
EXTENDS Naturals
CONSTANTS OK
VARIABLES x, c, b, s, t
Init == x = 0 /\ c = 0 /\ b = 0 /\ s = {} /\ t = {}
Grow == /\ b = 0 /\ s = {}
        /\ \/ s' = s \cup {<<x, 0>>}
           \/ s' = s \cup {<<x + 2500, 0>>}
        /\ UNCHANGED <<x, c, b, t>>
CopyT == b = 0 /\ t = {} /\ t' = s /\ UNCHANGED <<x, c, b, s>>
StepB == b = 0 /\ b' = OK /\ UNCHANGED <<x, c, s, t>>
Take == b = OK /\ \E <<d, v>> \in t : v = 0 /\ t' = t \ {<<d, v>>} /\ UNCHANGED <<x, c, b, s>>
Inc == c' = c + 1 /\ UNCHANGED <<x, b, s, t>>
Next == Grow \/ CopyT \/ StepB \/ Take \/ Inc
Inv == x \in 0..2499 /\ t \subseteq ((0..4999) \X {0})
====
