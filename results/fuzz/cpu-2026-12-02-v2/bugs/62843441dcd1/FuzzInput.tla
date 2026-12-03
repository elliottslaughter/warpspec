------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Seq(Set(Str)), field1: Seq(Bool) };
  *)
  var0

VARIABLE
  (*
    @type: Set(Bool);
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Int);
*)
Op2 ==
  Cardinality({ [field2 |->
        [field3 |->
            [ terminalArg3 \in { "1", "2", "3" } |-> "default_OF_MODEL" ]]],
    [
      terminalArg4 \in { TRUE, FALSE } |->
        [field2 |->
            [field3 |->
                [ terminalArg5 \in { "1", "2", "3" } |-> "default_OF_MODEL" ]]]
    ][
      FALSE
    ],
    [field2 |->
        [field3 |->
            [ terminalArg6 \in { "1", "2", "3" } |-> "default_OF_MODEL" ]]] })

(*
  @type: (() => Bool);
*)
Act10 ==
  var1'
    = { ({
        (1):
          mapped11 \in
            { (LET (*
                @type: (() => Str);
              *)
              LocalOp12 == CHOOSE bound13 \in {""}: FALSE
              IN
              ""),
              "" }
      }
        \subseteq { 1, 2, 3 }),
      FALSE,
      FALSE,
      FALSE,
      FALSE,
      FALSE }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {<<
        <<[field0 |-> <<{"1"}, {"2"}, {"3"}>>, field1 |-> <<TRUE, FALSE>>]>>, <<
          {"1"}, {"2"}, {"3"}
        >>, <<
          [ indexedArg14 \in {TRUE} |-> TRUE ], [
            indexedArg15 \in {FALSE} |->
              FALSE
          ]
        >>
      >>[
        1
      ][
        1
      ]}
        \union { [field0 |-> <<{"1"}>>, field1 |-> <<TRUE>>],
          [field0 |-> <<{"2"}>>, field1 |-> <<FALSE>>],
          [field0 |-> <<{"3"}>>, field1 |-> <<TRUE>>] }
    /\ var1 = { TRUE, FALSE }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam16 \in { [field7 |->
            LET (*
              @type: ((MODEL, Set(MODEL)) => { field13: Bool, field14: Seq(Bool), field15: { field16: Seq(Int) }, field17: MODEL, field18: (<<Int>> -> Bool) });
            *)
            LocalOp19(parameter17, parameter18) ==
              [field13 |-> FALSE,
                field14 |-> <<TRUE, FALSE>>,
                field15 |-> [field16 |-> <<1, 2, 3>>],
                field17 |-> parameter17,
                field18 |->
                  [ terminalArg20 \in { <<1>>, <<2>>, <<3>> } |-> FALSE ]]
            IN
            [field8 |-> [ terminalArg21 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg22 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]],
        [field7 |->
            [field8 |-> [ terminalArg23 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg24 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]],
        [field7 |->
            [field8 |-> [ terminalArg25 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg26 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]],
        [field7 |->
            [field8 |-> [ terminalArg27 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg28 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]],
        [field7 |->
            [field8 |-> [ terminalArg29 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg30 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]],
        [field7 |->
            [field8 |-> [ terminalArg31 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg32 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]],
        [field7 |->
            [field8 |-> [ terminalArg33 \in { 1, 2, 3 } |-> 1 ],
              field9 |-> [ terminalArg34 \in { 1, 2, 3 } |-> "" ],
              field10 |-> <<1, 2, 3>>,
              field11 |-> [field12 |-> FALSE]]] }:
        step < 5
          /\ var0'
            = [field0 |-> <<{"1"}, {"2"}, {"3"}>>, field1 |-> <<TRUE, FALSE>>]
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \A q7 \in { (IF LET (*
      @type: (() => Str);
    *)
    LocalOp8 ==
      CHOOSE bound9 \in {[field4 |-> "",
        field5 |-> "",
        field6 |-> <<var1, FALSE>>][
        "field4"
      ]}:
        FALSE
    IN
    FALSE
    THEN <<"">>
    ELSE <<"">>),
    <<"">> }:
    FALSE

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
Prop == FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
