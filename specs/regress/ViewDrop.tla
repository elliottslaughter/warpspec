---- MODULE ViewDrop ----
\* The VIEW keeps one state per value of x, so steps and log, which only record the path,
\* do not split states; each x is first reached by one path, so the counts do not depend on
\* the order states are explored. LongestCommonPrefix of packed sequences, and SubSeq to the
\* end, whose bound check folds
EXTENDS Naturals, Sequences, SequencesExt
VARIABLES x, steps, log
Init == x = 0 /\ steps = 0 /\ log = <<>>
Next == \/ /\ x < 3
           /\ x' = x + 1
           /\ steps' = steps + 1
           /\ log' = Append(log, x)
        \/ /\ x > 0
           /\ x' = x - 1
           /\ steps' = steps + 1
           /\ UNCHANGED log
View == x
Inv == /\ LongestCommonPrefix({log, Append(log, 9)}) = log
       /\ LongestCommonPrefix({log, SubSeq(log, 1, Len(log) - 1)}) = SubSeq(log, 1, Len(log) - 1)
       /\ steps = x
       /\ log = <<>> \/ SubSeq(log, 2, Len(log)) = Tail(log)
====
