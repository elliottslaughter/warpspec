---- MODULE InferredWideCodeLimit ----
EXTENDS Naturals
VARIABLES x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26
Init == x = 0 /\ s = {} /\ c1 = {} /\ c2 = {} /\ c3 = {} /\ c4 = {} /\ c5 = {} /\ c6 = {} /\ c7 = {} /\ c8 = {} /\ c9 = {} /\ c10 = {} /\ c11 = {} /\ c12 = {} /\ c13 = {} /\ c14 = {} /\ c15 = {} /\ c16 = {} /\ c17 = {} /\ c18 = {} /\ c19 = {} /\ c20 = {} /\ c21 = {} /\ c22 = {} /\ c23 = {} /\ c24 = {} /\ c25 = {} /\ c26 = {}
Grow == /\ s = {}
        /\ \/ s' = s \cup {[a |-> x, b |-> 0]}
           \/ s' = s \cup {[a |-> x + 2500, b |-> 0]}
        /\ UNCHANGED <<x, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del1 == \E <<d, v>> \in c1 : d = 1 /\ c1' = c1 \ {<<d, v>>} /\ UNCHANGED <<x, s, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del2 == \E <<d, v>> \in c2 : d = 1 /\ c2' = c2 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del3 == \E <<d, v>> \in c3 : d = 1 /\ c3' = c3 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del4 == \E <<d, v>> \in c4 : d = 1 /\ c4' = c4 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del5 == \E <<d, v>> \in c5 : d = 1 /\ c5' = c5 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del6 == \E <<d, v>> \in c6 : d = 1 /\ c6' = c6 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del7 == \E <<d, v>> \in c7 : d = 1 /\ c7' = c7 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del8 == \E <<d, v>> \in c8 : d = 1 /\ c8' = c8 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del9 == \E <<d, v>> \in c9 : d = 1 /\ c9' = c9 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del10 == \E <<d, v>> \in c10 : d = 1 /\ c10' = c10 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del11 == \E <<d, v>> \in c11 : d = 1 /\ c11' = c11 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del12 == \E <<d, v>> \in c12 : d = 1 /\ c12' = c12 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del13 == \E <<d, v>> \in c13 : d = 1 /\ c13' = c13 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del14 == \E <<d, v>> \in c14 : d = 1 /\ c14' = c14 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del15 == \E <<d, v>> \in c15 : d = 1 /\ c15' = c15 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del16 == \E <<d, v>> \in c16 : d = 1 /\ c16' = c16 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c17, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del17 == \E <<d, v>> \in c17 : d = 1 /\ c17' = c17 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c18, c19, c20, c21, c22, c23, c24, c25, c26>>
Del18 == \E <<d, v>> \in c18 : d = 1 /\ c18' = c18 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c19, c20, c21, c22, c23, c24, c25, c26>>
Del19 == \E <<d, v>> \in c19 : d = 1 /\ c19' = c19 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c20, c21, c22, c23, c24, c25, c26>>
Del20 == \E <<d, v>> \in c20 : d = 1 /\ c20' = c20 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c21, c22, c23, c24, c25, c26>>
Del21 == \E <<d, v>> \in c21 : d = 1 /\ c21' = c21 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c22, c23, c24, c25, c26>>
Del22 == \E <<d, v>> \in c22 : d = 1 /\ c22' = c22 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c23, c24, c25, c26>>
Del23 == \E <<d, v>> \in c23 : d = 1 /\ c23' = c23 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c24, c25, c26>>
Del24 == \E <<d, v>> \in c24 : d = 1 /\ c24' = c24 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c25, c26>>
Del25 == \E <<d, v>> \in c25 : d = 1 /\ c25' = c25 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c26>>
Del26 == \E <<d, v>> \in c26 : d = 1 /\ c26' = c26 \ {<<d, v>>} /\ UNCHANGED <<x, s, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20, c21, c22, c23, c24, c25>>
Next == Grow \/ Del1 \/ Del2 \/ Del3 \/ Del4 \/ Del5 \/ Del6 \/ Del7 \/ Del8 \/ Del9 \/ Del10 \/ Del11 \/ Del12 \/ Del13 \/ Del14 \/ Del15 \/ Del16 \/ Del17 \/ Del18 \/ Del19 \/ Del20 \/ Del21 \/ Del22 \/ Del23 \/ Del24 \/ Del25 \/ Del26
Inv == x \in 0..2499 /\ c1 \subseteq ({1, 2} \X (0..28)) /\ c2 \subseteq ({1, 2} \X (0..28)) /\ c3 \subseteq ({1, 2} \X (0..28)) /\ c4 \subseteq ({1, 2} \X (0..28)) /\ c5 \subseteq ({1, 2} \X (0..28)) /\ c6 \subseteq ({1, 2} \X (0..28)) /\ c7 \subseteq ({1, 2} \X (0..28)) /\ c8 \subseteq ({1, 2} \X (0..28)) /\ c9 \subseteq ({1, 2} \X (0..28)) /\ c10 \subseteq ({1, 2} \X (0..28)) /\ c11 \subseteq ({1, 2} \X (0..28)) /\ c12 \subseteq ({1, 2} \X (0..28)) /\ c13 \subseteq ({1, 2} \X (0..28)) /\ c14 \subseteq ({1, 2} \X (0..28)) /\ c15 \subseteq ({1, 2} \X (0..28)) /\ c16 \subseteq ({1, 2} \X (0..28)) /\ c17 \subseteq ({1, 2} \X (0..28)) /\ c18 \subseteq ({1, 2} \X (0..28)) /\ c19 \subseteq ({1, 2} \X (0..28)) /\ c20 \subseteq ({1, 2} \X (0..28)) /\ c21 \subseteq ({1, 2} \X (0..28)) /\ c22 \subseteq ({1, 2} \X (0..28)) /\ c23 \subseteq ({1, 2} \X (0..28)) /\ c24 \subseteq ({1, 2} \X (0..28)) /\ c25 \subseteq ({1, 2} \X (0..28)) /\ c26 \subseteq ({1, 2} \X (0..28))
====
