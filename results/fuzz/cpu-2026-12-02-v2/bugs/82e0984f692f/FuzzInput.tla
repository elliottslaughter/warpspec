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
  @type: (() => Bool);
*)
Act1 == var0' = 1

(*
  @type: (() => Bool);
*)
Init == var0 \in { 1, 1, 1 } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' \in { 1, var0, 1 } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<{ <<TRUE>>, <<FALSE>> }>> \in { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> }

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
Prop == (\E q2 \in { <<FALSE>>, <<FALSE>>, <<FALSE>> }: FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
