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
  @type: (() => Int);
*)
Op1 == 1

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in [ terminalArg4 \in { TRUE, FALSE } |-> { <<TRUE>>, <<FALSE>> } ][
        FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { FALSE, FALSE, FALSE, FALSE, FALSE, FALSE, FALSE }:
        step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*@type: ((Seq(Seq(Bool))) => Bool); *) LocalOp3(parameter2) == FALSE IN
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
