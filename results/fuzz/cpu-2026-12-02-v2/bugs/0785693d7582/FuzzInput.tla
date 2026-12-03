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
  @type: ((Bool) => Bool);
*)
Op2(parameter1) == parameter1

(*
  @type: (() => Bool);
*)
Act6 == var0' = 1

(*
  @type: (() => Bool);
*)
Init == var0 = Len(<<TRUE, FALSE>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' \in { 1, 2, 3 } \union { 1, 2, 3 } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \A q3 \in { [ indexedArg4 \in {TRUE} |-> TRUE ],
    [ indexedArg5 \in {FALSE} |-> FALSE ] }:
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
