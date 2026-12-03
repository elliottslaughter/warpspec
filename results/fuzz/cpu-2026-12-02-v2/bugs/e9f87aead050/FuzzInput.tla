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
  @type: ((MODEL) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in [ terminalArg3 \in { TRUE, FALSE } |-> { <<TRUE>>, <<FALSE>> } ][
        FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in (SubSeq(<<<<{"1"}>>, <<{"2"}>>, <<{"3"}>>>>, 1, 1))[1][
        1
      ]:
        step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == ENABLED (IsFiniteSet({ TRUE, FALSE }))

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
