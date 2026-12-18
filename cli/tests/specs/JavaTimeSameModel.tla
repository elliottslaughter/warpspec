---- MODULE JavaTimeSameModel ----
\* InferredWideRecvBump with the time stored in t: a retry reads the time the first generation read,
\* so it generates the same model, which is not searched again. TLC finds no error: 19 distinct
\* states, 41 generated
EXTENDS Naturals, TLC
VARIABLES x, k, t, msgs
T == JavaTime
Init == x = 0 /\ k = 0 /\ t = T /\ msgs = {}
Send == /\ k < 2 /\ k' = k + 1
        /\ \/ msgs' = msgs \cup {<<1, x>>}
           \/ msgs' = msgs \cup {<<2, x>>}
        /\ UNCHANGED <<x, t>>
Recv == \E <<d, v>> \in msgs : d = 1 /\ msgs' = msgs \ {<<d, v>>} /\ UNCHANGED <<x, k, t>>
Bump == \E m \in msgs : m[1] < 3 /\ msgs' = msgs \cup {<<m[1] + 2, m[2]>>} /\ UNCHANGED <<x, k, t>>
Next == Send \/ Recv \/ Bump
Inv == x \in 0..2499 /\ k \in 0..2
====
