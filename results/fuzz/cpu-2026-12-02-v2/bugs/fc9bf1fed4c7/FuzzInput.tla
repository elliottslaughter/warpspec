------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Bool };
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
Act2(actionArg1) == var0' = [field0 |-> actionArg1]

(*
  @type: (() => Bool);
*)
Init == var0 = [field0 |-> FALSE] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { (1 < 1), FALSE, FALSE, FALSE }:
        step < 5 /\ var0' = [field0 |-> FALSE] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == ~Head(<<TRUE, FALSE>>)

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
