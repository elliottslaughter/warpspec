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
Act4 == var0' = <<TRUE, FALSE>>

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { <<TRUE, FALSE>>, <<TRUE, FALSE>>, <<TRUE, FALSE>> } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: ((MODEL) => Bool); *) LocalOp3(parameter2) == FALSE IN FALSE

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
Prop == CASE step <= step -> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
