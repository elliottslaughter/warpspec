------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Int };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Set(Int)) => (Bool -> Bool));
*)
Op2(parameter1) == [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = Head((Tail((<<[field0 |-> 1], [field0 |-> 2], [field0 |-> 3]>>
        \o <<[field0 |-> 1], [field0 |-> 2], [field0 |-> 3]>>))))
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam8 \in { <<
          [field2 |-> <<<<TRUE, FALSE>>>>, field3 |-> FALSE]["field2"]
        >>,
        <<<<<<TRUE, FALSE>>>>>> }:
        step < 5 /\ var0' = [field0 |-> 1] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  <<
      [ indexedArg4 \in {[field1 |-> TRUE]} |-> TRUE ], [
        indexedArg5 \in {[field1 |-> FALSE]} |->
          FALSE
      ]
    >>
      = <<
        [ indexedArg6 \in {[field1 |-> TRUE]} |-> TRUE ], [
          indexedArg7 \in {[field1 |-> FALSE]} |->
            FALSE
        ]
      >>
    => FALSE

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
