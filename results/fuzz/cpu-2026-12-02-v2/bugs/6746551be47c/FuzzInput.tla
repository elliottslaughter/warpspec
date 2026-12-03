------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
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
  @type: ((Int) => Bool);
*)
Act4(actionArg3) == var0' = actionArg3

(*
  @type: (() => Bool);
*)
Init == var0 \in { 1, 2, 3 } \union { 1, 2, 3 } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ Act4(((1 + var0) + 1)) /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == IF FALSE THEN FALSE ELSE FALSE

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
Prop == [](<>(FALSE ~> FALSE))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
