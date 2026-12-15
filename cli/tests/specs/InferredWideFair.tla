---- MODULE InferredWideFair ----
\* msgs has no invariant type, and Send's records may take more values than a bitset holds (the
\* generator sees x range over 0..2499, though x stays 0), so msgs is too wide for a bitset.
\* Recv, under WF, receives one message with UNCHANGED outside the \E; held as handles, its
\* ENABLED does not generate, so msgs stays a sparse set
EXTENDS Naturals
VARIABLES x, k, msgs
Init == x = 0 /\ k = 0 /\ msgs = {}
Send == /\ k < 2 /\ k' = k + 1
        /\ \E d \in {1, 2} : msgs' = msgs \cup {[dst |-> d, v |-> x]}
        /\ UNCHANGED x
Recv == /\ \E m \in msgs : msgs' = msgs \ {m}
        /\ UNCHANGED <<x, k>>
Next == Send \/ Recv
vars == <<x, k, msgs>>
Spec == Init /\ [][Next]_vars /\ WF_vars(Recv)
Drains == <>[](\A m \in msgs : m.dst = 3) \/ <>(k = 2)
Count == []<>(\E m \in msgs : m.dst = 1) \/ <>[](msgs = {}) \/ <>[](k = 2)
Inv == x \in 0..2499 /\ k \in 0..2
====
