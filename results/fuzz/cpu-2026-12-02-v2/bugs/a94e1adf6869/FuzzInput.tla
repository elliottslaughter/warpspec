------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (Bool -> Bool);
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
Init == var0 = [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (IF FALSE
        THEN var0' = [ terminalArg4 \in { TRUE, FALSE } |-> FALSE ]
        ELSE var0' = [ terminalArg5 \in { TRUE, FALSE } |-> FALSE ])
        /\ step' = step + 1))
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
Prop == step < 1

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
