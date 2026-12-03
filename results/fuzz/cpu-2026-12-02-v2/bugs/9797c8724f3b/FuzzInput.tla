------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Int);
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
Init ==
  var0
      \in (IF FALSE
      THEN [field0 |-> FALSE, field1 |-> { <<1>>, <<2>>, <<3>> }]
      ELSE [field0 |-> FALSE, field1 |-> { <<1>>, <<2>>, <<3>> }])[
        "field1"
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in (CASE IsFiniteSet((IF <<
              { [ indexedArg2 \in {"value1_OF_MODEL"} |-> {[field3 |-> "1"]} ],
                [ indexedArg3 \in {"value2_OF_MODEL"} |-> {[field3 |-> "2"]} ],
                [ indexedArg4 \in {"value3_OF_MODEL"} |-> {[field3 |-> "3"]} ] }
            >>[
              1
            ]
              \subseteq { [
                  indexedArg5 \in {"value1_OF_MODEL"} |->
                    {[field3 |-> "1"]}
                ],
                [ indexedArg6 \in {"value2_OF_MODEL"} |-> {[field3 |-> "2"]} ],
                [ indexedArg7 \in {"value3_OF_MODEL"} |-> {[field3 |-> "3"]} ] }
            THEN { 1, 2, 3 }
            ELSE { 1, 2, 3 }))
              -> [
                terminalArg8 \in
                  { [field2 |-> 1], [field2 |-> 2], [field2 |-> 3] } |->
                  <<{<<1>>}, {<<2>>}, {<<3>>}>>
              ])[
            [field2 |-> 1]
          ][
            1
          ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  { "1", "2", "3" }
    \subseteq { (LET (*
        @type: (() => Str);
      *)
      LocalOp1 ==
        Head((IF FALSE \notin { TRUE, FALSE } <=> FALSE
        THEN <<"1", "2", "3">>
        ELSE <<"1", "2", "3">>))
      IN
      ""),
      "" }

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
