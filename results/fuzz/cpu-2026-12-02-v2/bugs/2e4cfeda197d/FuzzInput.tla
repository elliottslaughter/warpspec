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
  @type: (({ field0: Bool }) => Bool);
*)
Act3(actionArg2) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = (FALSE /= FALSE) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { [field1 |-> ""]["field1"], "", "", "", "", "" }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (\E q1 \in { TRUE, FALSE }: q1) <=> FALSE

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
