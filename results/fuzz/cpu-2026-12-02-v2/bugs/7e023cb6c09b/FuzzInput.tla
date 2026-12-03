------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: (Bool -> { field1: Str }), field2: { field3: Bool } };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => <<(Str -> <<MODEL, Str, Str, Bool>>)>>);
*)
Op1 ==
  [field4 |->
      <<
        [
          terminalArg2 \in { "1", "2", "3" } |->
            <<"default_OF_MODEL", "", "", FALSE>>
        ]
      >>][
    "field4"
  ]

(*
  @type: ((MODEL, { field5: { field6: (Bool -> Str), field7: Bool } }) => Bool);
*)
Act5(actionArg3, actionArg4) ==
  var0'
    \in [field8 |->
        <<
          {[field0 |-> [ indexedArg6 \in {TRUE} |-> [field1 |-> "1"] ],
            field2 |-> [field3 |-> TRUE]]}, {[field0 |->
              [ indexedArg7 \in {FALSE} |-> [field1 |-> "2"] ],
            field2 |-> [field3 |-> FALSE]]}, {[field0 |->
              [ indexedArg8 \in {TRUE} |-> [field1 |-> "3"] ],
            field2 |-> [field3 |-> TRUE]]}
        >>][
      "field8"
    ][
      1
    ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {
        ([field0 |->
            [ terminalArg12 \in { TRUE, FALSE } |-> [field1 |-> mapped10] ],
          field2 |-> [field3 |-> FALSE]]):
          mapped9 \in { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> },
          mapped10 \in { "1", "2", "3" },
          mapped11 \in
            { <<<<{"value1_OF_MODEL"}, "1">>>>,
              <<<<{"value2_OF_MODEL"}, "2">>>>,
              <<<<{"value3_OF_MODEL"}, "3">>>> }
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam13 \in ({
        filtered14 \in
          (IF <<FALSE>>[1]
          THEN [field13 |-> { "1", "2", "3" },
            field14 |-> 1,
            field15 |-> { [field9 |-> 1], [field9 |-> 2], [field9 |-> 3] },
            field16 |-> <<<<1, 2, 3>>>>,
            field17 |-> FALSE,
            field18 |->
              [
                terminalArg15 \in
                  { [field10 |-> TRUE,
                      field11 |-> "value1_OF_MODEL",
                      field12 |-> 1],
                    [field10 |-> FALSE,
                      field11 |-> "value2_OF_MODEL",
                      field12 |-> 2],
                    [field10 |-> TRUE,
                      field11 |-> "value3_OF_MODEL",
                      field12 |-> 3] } |->
                  FALSE
              ]]
          ELSE [field13 |-> { "1", "2", "3" },
            field14 |-> 1,
            field15 |-> { [field9 |-> 1], [field9 |-> 2], [field9 |-> 3] },
            field16 |-> <<<<1, 2, 3>>>>,
            field17 |-> FALSE,
            field18 |->
              [
                terminalArg16 \in
                  { [field10 |-> TRUE,
                      field11 |-> "value1_OF_MODEL",
                      field12 |-> 1],
                    [field10 |-> FALSE,
                      field11 |-> "value2_OF_MODEL",
                      field12 |-> 2],
                    [field10 |-> TRUE,
                      field11 |-> "value3_OF_MODEL",
                      field12 |-> 3] } |->
                  FALSE
              ]])[
            "field15"
          ]:
          FALSE
      }
        \union { [field9 |-> 1], [field9 |-> 2], [field9 |-> 3] })
        \intersect { [field9 |-> 1], [field9 |-> 2], [field9 |-> 3] }:
        step < 5
          /\ var0'
            = [field0 |->
                [ terminalArg17 \in { TRUE, FALSE } |-> [field1 |-> ""] ],
              field2 |-> [field3 |-> FALSE]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
