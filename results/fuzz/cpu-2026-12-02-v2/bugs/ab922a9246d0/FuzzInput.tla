------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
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
Act3 == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { FALSE, FALSE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { (FALSE): mapped5 \in { var0, FALSE, var0 } }:
        step < 5 /\ var0' = actionParam4 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (IF var0 THEN "" ELSE "") = ""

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
Prop == Op2((CASE FALSE -> <<"1", "2", "3">>)[step])

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
