------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool) => Bool);
*)
Op2(parameter1) == parameter1

(*
  @type: (() => Bool);
*)
Init == var0 = <<"1", "2", "3">>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in LET (*@type: (() => Bool); *) LocalOp5 == FALSE IN
      { <<TRUE>>, <<FALSE>> }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: (() => Bool); *) LocalOp3 == FALSE IN FALSE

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
Prop ==
  <>("default_OF_MODEL" \in { "value1_OF_MODEL", "value2_OF_MODEL" } ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
