---- MODULE FuzzTupleGrow ----
\* F3: with no TypeOK, v's shape comes from Init alone, so the longer tuple
\* Next builds is outside the encoding. TLC passes with 2 distinct states;
\* warpspec stops with encoding_overflow (75)
EXTENDS Naturals, Sequences
VARIABLE v
Init == v = <<1>>
Next == v = <<1>> /\ v' = <<1, 2>>
Inv == TRUE
====
