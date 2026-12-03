------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (Str -> <<Bool>>);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Seq(Int), Seq({ field1: Bool })) => Bool);
*)
Act4(actionArg2, actionArg3) ==
  var0' = [ terminalArg5 \in { "1", "2", "3" } |-> <<FALSE>> ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (IF LET (*@type: ((Bool) => Bool); *) LocalOp7(parameter6) == FALSE IN
      FALSE
      THEN [ terminalArg8 \in { "1", "2", "3" } |-> <<FALSE>> ]
      ELSE [ terminalArg9 \in { "1", "2", "3" } |-> <<FALSE>> ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in DOMAIN ([
            terminalArg10 \in
              { [ indexedArg11 \in {"1"} |-> <<TRUE>> ],
                [ indexedArg12 \in {"2"} |-> <<FALSE>> ],
                [ indexedArg13 \in {"3"} |-> <<TRUE>> ] } |->
              [
                terminalArg14 \in
                  { {[field2 |-> "value1_OF_MODEL"]},
                    {[field2 |-> "value2_OF_MODEL"]} } |->
                  <<1>>
              ]
          ])
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  CHOOSE bound1 \in (IF FALSE
  THEN [field0 |-> { TRUE, FALSE }]
  ELSE [field0 |-> { TRUE, FALSE }])[
    "field0"
  ]:
    bound1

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
Prop == [](step > (step + 1) - step) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
