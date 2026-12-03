------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
  *)
  var0

VARIABLE
  (*
    @type: <<Set((Bool -> Bool))>>;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Seq((MODEL -> Str)));
*)
Op2 ==
  Tail((Head([field0 |->
      <<
        <<[ indexedArg3 \in {"value1_OF_MODEL"} |-> "1" ]>>, <<
          [ indexedArg4 \in {"value2_OF_MODEL"} |-> "2" ]
        >>, <<[ indexedArg5 \in {"value3_OF_MODEL"} |-> "3" ]>>
      >>][
    "field0"
  ])))

(*
  @type: (() => Bool);
*)
Init ==
  var0 = <<<<"1", "2", "3">>, <<"1", "2", "3">>>>[1][1]
    /\ var1
      = <<
        { [ indexedArg6 \in {TRUE} |-> TRUE ],
          [ indexedArg7 \in {FALSE} |-> FALSE ] }
      >>
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam8 \in (CASE {[field3 |-> [ <<var0>> EXCEPT ![1] = "" ],
          field4 |-> { "value1_OF_MODEL", "value2_OF_MODEL" },
          field5 |-> 1,
          field6 |-> 1]}
          \subseteq { [field3 |-> <<"1">>,
              field4 |-> {"value1_OF_MODEL"},
              field5 |-> 1,
              field6 |-> 1],
            [field3 |-> <<"2">>,
              field4 |-> {"value2_OF_MODEL"},
              field5 |-> 2,
              field6 |-> 2],
            [field3 |-> <<"3">>,
              field4 |-> {"value3_OF_MODEL"},
              field5 |-> 3,
              field6 |-> 3] }
          -> { "1", "2", "3" })
        \union { "1", "2", "3" }:
        step < 5
          /\ var0' = ""
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  BOOLEAN
    \subseteq (CASE ENABLED FALSE
        -> [field1 |-> step, field2 |-> { TRUE, FALSE }])[
      "field2"
    ]

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  (<<
    FALSE, ({ {<<{TRUE}, TRUE>>}, {<<{FALSE}, FALSE>>} }
      \subseteq { {<<{TRUE}, TRUE>>}, {<<{FALSE}, FALSE>>} })
  >>
    \o <<TRUE, FALSE>>)[
    1
  ]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
