------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Str) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { "default_OF_MODEL", "default_OF_MODEL", "default_OF_MODEL" }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { <<<<[field0 |-> "1"]>>, TRUE>>,
        <<<<[field0 |-> "2"]>>, FALSE>>,
        <<<<[field0 |-> "3"]>>, TRUE>> }:
        step < 5 /\ var0' = "default_OF_MODEL" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == CASE <<FALSE>>[1] -> FALSE

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == (IF \A q4 \in { TRUE, FALSE }: q4 THEN "" ELSE "") /= ""

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
