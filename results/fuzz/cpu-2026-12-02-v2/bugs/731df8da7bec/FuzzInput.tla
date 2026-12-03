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
  @type: (() => Bool);
*)
Op1 == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = [field0 |-> ""]["field0"] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { 1, 1, 1 }: step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == TRUE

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
Prop == [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ][FALSE]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
