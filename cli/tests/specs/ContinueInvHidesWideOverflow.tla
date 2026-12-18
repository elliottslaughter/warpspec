---- MODULE ContinueInvHidesWideOverflow ----
\* Under --continue the search with s a sparse set finds Bad false and then overflows at Bump, an
\* overflow TLC does not see: TLC's -continue reports Bad and ends with no error, 7 distinct
\* states, 13 generated, depth 4. The retry is called for though the report names Bad
EXTENDS Naturals
VARIABLES x, s
Init == x = 0 /\ s = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {[a |-> x, b |-> 0]}
           \/ s' = s \cup {[a |-> x + 2500, b |-> 0]}
        /\ UNCHANGED x
Bump == /\ \E m \in s : /\ m.b < 2
                        /\ s' = s \cup {[a |-> m.a, b |-> m.b + 1]}
        /\ UNCHANGED x
Next == Grow \/ Bump
Inv == x \in 0..2499
Bad == s = {}
====
