---- MODULE InferredWideRecv ----
\* msgs has no invariant type, and Send's pairs may take more values than a bitset holds (the
\* generator sees x range over 0..2499, though x stays 0), so msgs is too wide for a bitset. Held
\* as handles, Recv's `\E <<d, v>> \in msgs` with an assignment inside does not generate, so msgs
\* stays a sparse set, as before an inferred set too wide for a bitset was held as handles
EXTENDS Naturals
VARIABLES x, k, msgs
Init == x = 0 /\ k = 0 /\ msgs = {}
Send == /\ k < 2 /\ k' = k + 1
        /\ \E d \in {1, 2} : msgs' = msgs \cup {<<d, x>>}
        /\ UNCHANGED x
Recv == \E <<d, v>> \in msgs : d = 1 /\ msgs' = msgs \ {<<d, v>>} /\ UNCHANGED <<x, k>>
Next == Send \/ Recv
Inv == x \in 0..2499 /\ k \in 0..2
====
