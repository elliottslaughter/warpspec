---- MODULE GpuReportBlocked ----
\* Two reasons the GPU cannot check this model, in two categories the generator refuses
\* before lowering: a sequence of sequences no length bound packs, held as interned
\* handles, and a PrintT call Next makes for each state
EXTENDS Naturals, Sequences, TLC
CONSTANT P
VARIABLE q
Init == q = << >>
Next == /\ Len(q) < 2
        /\ \E p \in P, i \in 1..2 : q' = Append(q, [j \in 1..(i + Len(q)) |-> p])
        /\ PrintT(Len(q))
TypeOK == q \in Seq(Seq(P))
====
