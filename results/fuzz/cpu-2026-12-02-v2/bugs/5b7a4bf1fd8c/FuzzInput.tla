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
  @type: (() => Bool);
*)
Act2 == var0' = [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init == var0 = <<[ terminalArg4 \in { TRUE, FALSE } |-> FALSE ]>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ Act2
        /\ step' = step + 1
        /\ (CHOOSE bound5 \in { TRUE, FALSE }: bound5)'))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \E q1 \in { "default_OF_MODEL", "default_OF_MODEL", "default_OF_MODEL" }:
    FALSE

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
