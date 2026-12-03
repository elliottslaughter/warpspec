---------------------------- MODULE MapClash ----------------------------
\* TLC stops on a comparison it cannot make rather than finding the values unequal: a
\* function with a Boolean or a typed model value, a member of a listed set that is no
\* function, a domain of one size whose keys are of another kind, and an EXCEPT key of
\* another kind than a nonempty domain's
EXTENDS Naturals
CONSTANT m
VARIABLES f, b
Init == /\ f \in {<<>>, [i \in {0} |-> 1]}
        /\ b \in BOOLEAN
Next == UNCHANGED <<f, b>>
CmpBool == f /= b
CmpModel == f /= m
InInt == f \notin {7}
CmpKeys == f /= [i \in {"a"} |-> 1]
InKeys == f \notin [{"a"} -> Nat]
ExceptKey == f /= <<>> => [f EXCEPT !["a"] = 1] = f
=============================================================================
