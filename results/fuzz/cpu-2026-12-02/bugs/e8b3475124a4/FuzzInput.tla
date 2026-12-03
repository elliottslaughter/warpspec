------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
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
Act2 == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [field0 |-> var0]["field0"]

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
Prop ==
  <<[ indexedArg3 \in {TRUE} |-> TRUE ], [ indexedArg4 \in {FALSE} |-> FALSE ]>>
    /= <<
      [ indexedArg5 \in {TRUE} |-> TRUE ], [ indexedArg6 \in {FALSE} |-> FALSE ]
    >>

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
