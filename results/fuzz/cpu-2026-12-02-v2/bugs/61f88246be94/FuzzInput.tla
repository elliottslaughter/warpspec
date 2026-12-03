------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Bool);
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
Act3(actionArg2) == var0' = { TRUE, FALSE }

(*
  @type: (() => Bool);
*)
Init == var0 = { TRUE, FALSE } \ { TRUE, FALSE } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' \in { (var0): mapped4 \in { TRUE, FALSE } }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [ terminalArg1 \in { TRUE, FALSE } |-> FALSE ][FALSE]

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
Prop == <>([]([]FALSE))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
