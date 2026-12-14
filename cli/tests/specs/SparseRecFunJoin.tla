---- MODULE SparseRecFunJoin ----
\* A union of messages built two ways: a record literal, which the generator types as a record,
\* and a set map of records built by a function constructor on their field names, which it types
\* as functions on strings. TLC holds the two to be the same values. The set map's images may
\* take more values than a bitset holds, so they form a sparse set, and the union must join the
\* two member types to store into msgs, a sparse set of records. Echo builds through Mk a record
\* equal to one the literal added, which must be the same member, so the state does not change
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
        /\ msgs' = msgs \cup {[t |-> "ping", d |-> 0, v |-> k, w |-> k]}
                        \cup {Mk("req", p, k, k) : p \in on}
        /\ UNCHANGED on
Echo == /\ k > 0
        /\ msgs' = msgs \cup {Mk("ping", p - 1, k - 1, k - 1) : p \in on}
        /\ UNCHANGED <<k, on>>
Next == Add \/ Send \/ Echo
TypeOK == /\ k \in 0..31
          /\ on \subseteq 1..8
          /\ msgs \subseteq [t : {"ping", "req"}, d : 0..8, v : 0..31, w : 0..31]
====
