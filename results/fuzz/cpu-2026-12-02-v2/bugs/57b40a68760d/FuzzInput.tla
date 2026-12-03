------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq({ field0: Bool });
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Str, Bool) => Bool);
*)
Op3(parameter1, parameter2) == parameter2

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in [
        terminalArg4 \in { TRUE, FALSE } |->
          { <<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>> }
      ][
        FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ [ terminalArg5 \in { "1", "2", "3" } |-> FALSE ]
          \in { [ indexedArg6 \in {"1"} |-> TRUE ],
            [ indexedArg7 \in {"2"} |-> FALSE ],
            [ indexedArg8 \in {"3"} |-> TRUE ] }
        /\ var0' = <<[field0 |-> TRUE], [field0 |-> FALSE]>>
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  { <<"1", "2", "3">>, <<"1", "2", "3">>, <<"1", "2", "3">> }
    \subseteq { <<"1">>, <<"2">>, <<"3">> }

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
