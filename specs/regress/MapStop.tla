---------------------------- MODULE MapStop ----------------------------
\* Where TLC's result turns on something the run cannot follow, the run stops: the order a
\* constant union's parts are written in, when a part that holds the function comes with
\* one TLC stops on, and whether an empty function is the tuple <<>>, which TLC stops on
\* for a string EXCEPT key where it leaves a function built empty as it is
EXTENDS Naturals
VARIABLE f
Init == f \in {<<>>, [i \in {0} |-> 4], [i \in {1} |-> 5]}
Next == UNCHANGED f
Union == DOMAIN f = {0} => f \in ([{0} -> Nat] \cup Nat)
ExceptEmpty == DOMAIN f = {} => [f EXCEPT !["a"] = 1] = f
=============================================================================
