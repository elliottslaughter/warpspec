------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Bool);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((<<Bool>>) => Bool);
*)
Act2(actionArg1) == var0' = <<TRUE, FALSE>>

(*
  @type: (() => Bool);
*)
Init == var0 = <<FALSE, FALSE, FALSE>> /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in DOMAIN <<[field0 |-> FALSE]>>:
        step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step <= step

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
