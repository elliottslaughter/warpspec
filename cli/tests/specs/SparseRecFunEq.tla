---- MODULE SparseRecFunEq ----
\* A sparse set of records compared with a sparse set of the same records built by a function
\* constructor on their field names, which the generator types as functions on strings. TLC
\* holds the two sets equal, so NeverSame is violated once msgs holds the message Send added
\* and k - 1 is the k it was sent at, after Add then Send; a comparison that took the two member
\* types for kinds that are never equal would find NeverSame always true. Differ compares sets of
\* one size whose members differ, which must not compare equal (SparseRecFunEqDiffer.cfg)
EXTENDS Naturals
VARIABLES k, on, msgs
Mk(t, d, v, w) == [f \in {"t", "d", "v", "w"} |->
                     IF f = "t" THEN t ELSE IF f = "d" THEN d ELSE IF f = "v" THEN v ELSE w]
Init == k = 0 /\ on = {} /\ msgs = {}
Add == /\ on = {}
       /\ on' = {1}
       /\ UNCHANGED <<k, msgs>>
Send == /\ k < 2
        /\ k' = k + 1
        /\ msgs' = msgs \cup {[t |-> "req", d |-> p, v |-> k, w |-> k] : p \in on}
        /\ UNCHANGED on
Next == Add \/ Send
TypeOK == /\ k \in 0..31
          /\ on \subseteq 1..8
          /\ msgs \subseteq [t : {"req"}, d : 1..8, v : 0..31, w : 0..31]
NeverSame == msgs = {} \/ msgs # {Mk("req", p, k - 1, k - 1) : p \in on}
\* holds: the Mk-built set has a message with v = w = k, which msgs never holds at k
Differ == msgs = {} \/ msgs # {Mk("req", p, k, k) : p \in on}
====
