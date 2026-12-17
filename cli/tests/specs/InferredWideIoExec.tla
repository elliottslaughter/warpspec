---- MODULE InferredWideIoExec ----
EXTENDS Naturals, IOUtils
VARIABLES x, k, msgs
ASSUME IOExec(<<"sh", "-c", "echo tick >> ticks.log">>).exitValue = 0
Init == x = 0 /\ k = 0 /\ msgs = {}
Send == /\ k < 1 /\ k' = k + 1
        /\ \E d \in {1, 2} : msgs' = msgs \cup {<<d, x>>}
        /\ UNCHANGED x
Recv == \E <<d, v>> \in msgs : d = 1 /\ msgs' = msgs \ {<<d, v>>} /\ UNCHANGED <<x, k>>
Next == Send \/ Recv
Inv == x \in 0..2499 /\ k \in 0..1
====
