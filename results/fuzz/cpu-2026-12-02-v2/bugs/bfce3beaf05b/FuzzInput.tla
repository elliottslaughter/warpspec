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
  @type: ((((Bool) => Bool)) => Bool);
*)
Act2(actionArg1(_)) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { FALSE, FALSE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { (FALSE <=> var0),
        FALSE,
        var0,
        FALSE,
        var0,
        FALSE,
        var0 }:
        step < 5 /\ var0' = actionParam3 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step >= 1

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
Prop == <>IsFiniteSet({ step, 1, step })

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
