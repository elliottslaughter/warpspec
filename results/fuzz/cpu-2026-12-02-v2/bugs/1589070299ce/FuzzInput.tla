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
  @type: (({ field0: Bool }) => Bool);
*)
Act3(actionArg2) == var0' = ""

(*
  @type: (() => Bool);
*)
Init == var0 = [field1 |-> ""]["field1"] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { <<"default_OF_MODEL", "">>,
        <<"default_OF_MODEL", var0>>,
        <<"default_OF_MODEL", "">> }:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: (() => Bool); *) LocalOp1 == FALSE IN FALSE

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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
