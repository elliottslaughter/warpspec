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
Op1 == FALSE

(*
  @type: ((MODEL) => Bool);
*)
Act7(actionArg6) == var0' = [ terminalArg8 \in { TRUE, FALSE } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = <<
        [ indexedArg9 \in {TRUE} |-> TRUE ], [
          indexedArg10 \in {FALSE} |->
            FALSE
        ]
      >>[
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam11 \in { <<"1", <<"value1_OF_MODEL">>, TRUE>>,
        <<"2", <<"value2_OF_MODEL">>, FALSE>>,
        <<"3", <<"value3_OF_MODEL">>, TRUE>> }:
        step < 5
          /\ var0' = [ terminalArg12 \in { TRUE, FALSE } |-> FALSE ]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  { [ indexedArg2 \in {<<TRUE>>} |-> TRUE ],
    [ indexedArg3 \in {<<FALSE>>} |-> FALSE ] }
    \subseteq { [ indexedArg4 \in {<<TRUE>>} |-> TRUE ],
      [ indexedArg5 \in {<<FALSE>>} |-> FALSE ] }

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
