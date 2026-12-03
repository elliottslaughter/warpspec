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
Init == var0 = <<[ terminalArg2 \in { TRUE, FALSE } |-> FALSE ]>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { [ indexedArg3 \in {TRUE} |-> TRUE ],
            [ indexedArg4 \in {FALSE} |-> FALSE ] }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == CASE \E q1 \in { TRUE, FALSE }: q1 -> FALSE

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
Prop == CASE { step, 1, step } \subseteq { 1, 2, 3 } -> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
