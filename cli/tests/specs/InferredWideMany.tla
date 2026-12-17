---- MODULE InferredWideMany ----
EXTENDS Naturals, FiniteSets
VARIABLES x, k, v1, v2, v3, v4, v5, v6, v7, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18, v19, v20, v21, v22, v23, v24, v25, v26, v27, v28, v29, v30, v31, v32, v33, v34, v35, v36, v37, v38, v39, v40, v41, v42, v43, v44, v45, v46, v47, v48, v49, v50, v51, v52, v53, v54, v55, v56, v57, v58, v59, v60, v61, v62, v63, v64, v65
Init == x = 0 /\ k = 0 /\ v1 = {} /\ v2 = {} /\ v3 = {} /\ v4 = {} /\ v5 = {} /\ v6 = {} /\ v7 = {} /\ v8 = {} /\ v9 = {} /\ v10 = {} /\ v11 = {} /\ v12 = {} /\ v13 = {} /\ v14 = {} /\ v15 = {} /\ v16 = {} /\ v17 = {} /\ v18 = {} /\ v19 = {} /\ v20 = {} /\ v21 = {} /\ v22 = {} /\ v23 = {} /\ v24 = {} /\ v25 = {} /\ v26 = {} /\ v27 = {} /\ v28 = {} /\ v29 = {} /\ v30 = {} /\ v31 = {} /\ v32 = {} /\ v33 = {} /\ v34 = {} /\ v35 = {} /\ v36 = {} /\ v37 = {} /\ v38 = {} /\ v39 = {} /\ v40 = {} /\ v41 = {} /\ v42 = {} /\ v43 = {} /\ v44 = {} /\ v45 = {} /\ v46 = {} /\ v47 = {} /\ v48 = {} /\ v49 = {} /\ v50 = {} /\ v51 = {} /\ v52 = {} /\ v53 = {} /\ v54 = {} /\ v55 = {} /\ v56 = {} /\ v57 = {} /\ v58 = {} /\ v59 = {} /\ v60 = {} /\ v61 = {} /\ v62 = {} /\ v63 = {} /\ v64 = {} /\ v65 = {}
Send == /\ k = 0 /\ k' = 1
        /\ v1' = {<<1, x>>, <<2, x>>}
        /\ v2' = {<<1, x>>, <<2, x>>}
        /\ v3' = {<<1, x>>, <<2, x>>}
        /\ v4' = {<<1, x>>, <<2, x>>}
        /\ v5' = {<<1, x>>, <<2, x>>}
        /\ v6' = {<<1, x>>, <<2, x>>}
        /\ v7' = {<<1, x>>, <<2, x>>}
        /\ v8' = {<<1, x>>, <<2, x>>}
        /\ v9' = {<<1, x>>, <<2, x>>}
        /\ v10' = {<<1, x>>, <<2, x>>}
        /\ v11' = {<<1, x>>, <<2, x>>}
        /\ v12' = {<<1, x>>, <<2, x>>}
        /\ v13' = {<<1, x>>, <<2, x>>}
        /\ v14' = {<<1, x>>, <<2, x>>}
        /\ v15' = {<<1, x>>, <<2, x>>}
        /\ v16' = {<<1, x>>, <<2, x>>}
        /\ v17' = {<<1, x>>, <<2, x>>}
        /\ v18' = {<<1, x>>, <<2, x>>}
        /\ v19' = {<<1, x>>, <<2, x>>}
        /\ v20' = {<<1, x>>, <<2, x>>}
        /\ v21' = {<<1, x>>, <<2, x>>}
        /\ v22' = {<<1, x>>, <<2, x>>}
        /\ v23' = {<<1, x>>, <<2, x>>}
        /\ v24' = {<<1, x>>, <<2, x>>}
        /\ v25' = {<<1, x>>, <<2, x>>}
        /\ v26' = {<<1, x>>, <<2, x>>}
        /\ v27' = {<<1, x>>, <<2, x>>}
        /\ v28' = {<<1, x>>, <<2, x>>}
        /\ v29' = {<<1, x>>, <<2, x>>}
        /\ v30' = {<<1, x>>, <<2, x>>}
        /\ v31' = {<<1, x>>, <<2, x>>}
        /\ v32' = {<<1, x>>, <<2, x>>}
        /\ v33' = {<<1, x>>, <<2, x>>}
        /\ v34' = {<<1, x>>, <<2, x>>}
        /\ v35' = {<<1, x>>, <<2, x>>}
        /\ v36' = {<<1, x>>, <<2, x>>}
        /\ v37' = {<<1, x>>, <<2, x>>}
        /\ v38' = {<<1, x>>, <<2, x>>}
        /\ v39' = {<<1, x>>, <<2, x>>}
        /\ v40' = {<<1, x>>, <<2, x>>}
        /\ v41' = {<<1, x>>, <<2, x>>}
        /\ v42' = {<<1, x>>, <<2, x>>}
        /\ v43' = {<<1, x>>, <<2, x>>}
        /\ v44' = {<<1, x>>, <<2, x>>}
        /\ v45' = {<<1, x>>, <<2, x>>}
        /\ v46' = {<<1, x>>, <<2, x>>}
        /\ v47' = {<<1, x>>, <<2, x>>}
        /\ v48' = {<<1, x>>, <<2, x>>}
        /\ v49' = {<<1, x>>, <<2, x>>}
        /\ v50' = {<<1, x>>, <<2, x>>}
        /\ v51' = {<<1, x>>, <<2, x>>}
        /\ v52' = {<<1, x>>, <<2, x>>}
        /\ v53' = {<<1, x>>, <<2, x>>}
        /\ v54' = {<<1, x>>, <<2, x>>}
        /\ v55' = {<<1, x>>, <<2, x>>}
        /\ v56' = {<<1, x>>, <<2, x>>}
        /\ v57' = {<<1, x>>, <<2, x>>}
        /\ v58' = {<<1, x>>, <<2, x>>}
        /\ v59' = {<<1, x>>, <<2, x>>}
        /\ v60' = {<<1, x>>, <<2, x>>}
        /\ v61' = {<<1, x>>, <<2, x>>}
        /\ v62' = {<<1, x>>, <<2, x>>}
        /\ v63' = {<<1, x>>, <<2, x>>}
        /\ v64' = {<<1, x>>, <<2, x>>}
        /\ v65' = {<<1, x>>, <<2, x>>}
        /\ UNCHANGED x
Recv == \E <<d, v>> \in v1 : d = 1 /\ v1' = v1 \ {<<d, v>>} /\ UNCHANGED <<x, k, v2, v3, v4, v5, v6, v7, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18, v19, v20, v21, v22, v23, v24, v25, v26, v27, v28, v29, v30, v31, v32, v33, v34, v35, v36, v37, v38, v39, v40, v41, v42, v43, v44, v45, v46, v47, v48, v49, v50, v51, v52, v53, v54, v55, v56, v57, v58, v59, v60, v61, v62, v63, v64, v65>>
Next == Send \/ Recv
Inv == x \in 0..2499 /\ k \in 0..1 /\ Cardinality(v1) <= 2 /\ Cardinality(v2) <= 2 /\ Cardinality(v3) <= 2 /\ Cardinality(v4) <= 2 /\ Cardinality(v5) <= 2 /\ Cardinality(v6) <= 2 /\ Cardinality(v7) <= 2 /\ Cardinality(v8) <= 2 /\ Cardinality(v9) <= 2 /\ Cardinality(v10) <= 2 /\ Cardinality(v11) <= 2 /\ Cardinality(v12) <= 2 /\ Cardinality(v13) <= 2 /\ Cardinality(v14) <= 2 /\ Cardinality(v15) <= 2 /\ Cardinality(v16) <= 2 /\ Cardinality(v17) <= 2 /\ Cardinality(v18) <= 2 /\ Cardinality(v19) <= 2 /\ Cardinality(v20) <= 2 /\ Cardinality(v21) <= 2 /\ Cardinality(v22) <= 2 /\ Cardinality(v23) <= 2 /\ Cardinality(v24) <= 2 /\ Cardinality(v25) <= 2 /\ Cardinality(v26) <= 2 /\ Cardinality(v27) <= 2 /\ Cardinality(v28) <= 2 /\ Cardinality(v29) <= 2 /\ Cardinality(v30) <= 2 /\ Cardinality(v31) <= 2 /\ Cardinality(v32) <= 2 /\ Cardinality(v33) <= 2 /\ Cardinality(v34) <= 2 /\ Cardinality(v35) <= 2 /\ Cardinality(v36) <= 2 /\ Cardinality(v37) <= 2 /\ Cardinality(v38) <= 2 /\ Cardinality(v39) <= 2 /\ Cardinality(v40) <= 2 /\ Cardinality(v41) <= 2 /\ Cardinality(v42) <= 2 /\ Cardinality(v43) <= 2 /\ Cardinality(v44) <= 2 /\ Cardinality(v45) <= 2 /\ Cardinality(v46) <= 2 /\ Cardinality(v47) <= 2 /\ Cardinality(v48) <= 2 /\ Cardinality(v49) <= 2 /\ Cardinality(v50) <= 2 /\ Cardinality(v51) <= 2 /\ Cardinality(v52) <= 2 /\ Cardinality(v53) <= 2 /\ Cardinality(v54) <= 2 /\ Cardinality(v55) <= 2 /\ Cardinality(v56) <= 2 /\ Cardinality(v57) <= 2 /\ Cardinality(v58) <= 2 /\ Cardinality(v59) <= 2 /\ Cardinality(v60) <= 2 /\ Cardinality(v61) <= 2 /\ Cardinality(v62) <= 2 /\ Cardinality(v63) <= 2 /\ Cardinality(v64) <= 2 /\ Cardinality(v65) <= 2
====
