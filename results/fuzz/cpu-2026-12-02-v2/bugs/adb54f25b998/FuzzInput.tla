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
Act2(actionArg1) == var0' = <<TRUE, FALSE>>

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { <<TRUE, FALSE>>, <<TRUE, FALSE>>, <<TRUE, FALSE>> } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' = var0 \o <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE \notin { TRUE, FALSE } => FALSE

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
