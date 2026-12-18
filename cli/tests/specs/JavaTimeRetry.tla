---- MODULE JavaTimeRetry ----
\* The time, printed, passed to a process and stored in t, through a retry: the second generation
\* reads the seconds the first read, so the print, the process's output and the trace agree, and
\* the process runs once. TLC finds NoTwo false at depth 4
EXTENDS Naturals, Sequences, IOUtils, TLC
VARIABLES x, t, s
T == JavaTime
ASSUME PrintT(T)
ASSUME IOExec(<<"sh", "-c", "echo " \o ToString(T) \o " >> ticks">>).exitValue = 0
Init == x = 0 /\ t = T /\ s = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {[a |-> x, b |-> 0]}
           \/ s' = s \cup {[a |-> x + 2500, b |-> 0]}
        /\ UNCHANGED <<x, t>>
Bump == /\ \E m \in s : /\ m.b < 2
                        /\ s' = s \cup {[a |-> m.a, b |-> m.b + 1]}
        /\ UNCHANGED <<x, t>>
Next == Grow \/ Bump
Inv == x \in 0..2499
NoTwo == \A m \in s : m.b < 2
====
