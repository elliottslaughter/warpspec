---- MODULE InferredWideRecvBump ----
\* InferredWideRecv with Bump, which derives pairs whose first element msgs's listing never held,
\* so the model with msgs a sparse set stops with an encoding overflow at Bump. Held as handles,
\* Recv's `\E <<d, v>> \in msgs` with an assignment inside does not generate, so msgs stays a
\* sparse set and the model is the same. TLC finds no error: 19 distinct states, 41 generated
EXTENDS Naturals
VARIABLES x, k, msgs
Init == x = 0 /\ k = 0 /\ msgs = {}
Send == /\ k < 2 /\ k' = k + 1
        /\ \E d \in {1, 2} : msgs' = msgs \cup {<<d, x>>}
        /\ UNCHANGED x
Recv == \E <<d, v>> \in msgs : d = 1 /\ msgs' = msgs \ {<<d, v>>} /\ UNCHANGED <<x, k>>
Bump == \E m \in msgs : m[1] < 3 /\ msgs' = msgs \cup {<<m[1] + 2, m[2]>>} /\ UNCHANGED <<x, k>>
Next == Send \/ Recv \/ Bump
Inv == x \in 0..2499 /\ k \in 0..2
====
