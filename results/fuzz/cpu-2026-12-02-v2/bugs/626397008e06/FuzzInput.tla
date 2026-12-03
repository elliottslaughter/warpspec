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
  @type: ((Bool) => Bool);
*)
Op2(parameter1) == parameter1

(*
  @type: (() => Bool);
*)
Init == var0 = (CHOOSE bound4 \in { TRUE, FALSE }: bound4) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { [ indexedArg6 \in {"1"} |-> [field0 |-> 1] ],
        [ indexedArg7 \in {"2"} |-> [field0 |-> 2] ],
        [ indexedArg8 \in {"3"} |-> [field0 |-> 3] ] }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \A q3 \in { "1", "2", "3" }: FALSE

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
Prop == var0 /= FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
