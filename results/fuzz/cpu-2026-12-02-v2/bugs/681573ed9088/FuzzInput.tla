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
  @type: (() => Bool);
*)
Op1 == FALSE

(*
  @type: (() => Bool);
*)
Act2 == var0' = <<TRUE, FALSE>>

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { <<TRUE, FALSE>>, <<TRUE, FALSE>>, <<TRUE, FALSE>> } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { (1 + 1), 1, 1, 1, 1, 1, 1 }:
        step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<FALSE, FALSE>>[1]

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
Prop == <>([]([](FALSE ~> FALSE)))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
