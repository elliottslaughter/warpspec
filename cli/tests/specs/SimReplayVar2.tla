---- MODULE SimReplayVar2 ----
\* With s a sparse set, a simulation overflows at Bump; the retry walks the same seed with s held
\* as handles, where \E e \in s picks among the members in another order, and finds NoThree false.
\* Walking that behavior again with --replay needs --intern-wide-sets too. TLC's search finds
\* NoThree false
EXTENDS Naturals
VARIABLES x, y, m, s
Init == x = 0 /\ y = 0 /\ m = 0 /\ s = {}
ModeA == /\ m = 0 /\ m' = 1
         /\ \/ s' = s \cup {[k |-> 1, u |-> x + 2500, c |-> 0]}
            \/ s' = s \cup {[k |-> 2, t |-> x, c |-> 0]}
         /\ UNCHANGED <<x, y>>
Bump == /\ m = 1 /\ \E e \in s : e.c < 1 /\ s' = s \cup {[k |-> 2, t |-> 0, c |-> e.c + 1]} /\ UNCHANGED <<x, y, m>>
ModeB == /\ m = 0 /\ m' = 2
         /\ s' = s \cup {[k |-> 1, u |-> x + 1, c |-> 0]}
         /\ UNCHANGED <<x, y>>
ModeB2 == /\ m = 2 /\ m' = 3
          /\ s' = s \cup {[k |-> 2, t |-> x + 1, c |-> 0]}
          /\ UNCHANGED <<x, y>>
Pick == /\ m = 3 /\ y = 0
        /\ \E e \in s : /\ m' = 4
                        /\ y' = e.k
        /\ UNCHANGED <<x, s>>
Fail == /\ m = 4 /\ y = 2 /\ y' = 3 /\ UNCHANGED <<x, m, s>>
Next == ModeA \/ Bump \/ ModeB \/ ModeB2 \/ Pick \/ Fail
Inv == x \in 0..2499 /\ m \in 0..4
NoThree == y < 3
====
