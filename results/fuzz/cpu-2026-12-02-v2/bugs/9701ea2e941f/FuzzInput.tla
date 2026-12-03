------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Str);
  *)
  var0

VARIABLE
  (*
    @type: MODEL;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((MODEL, { field0: Str, field1: MODEL, field2: Seq(<<Int, Int, MODEL, MODEL>>), field3: Str, field4: { field5: Seq(Bool), field6: Str, field7: (Int -> Str) } }, <<Seq(Int)>>) => Bool);
*)
Op5(parameter2, parameter3, parameter4) == FALSE

(*
  @type: (((((Bool -> Bool) -> Bool) -> Set(Seq(Int)))) => Bool);
*)
Act42(actionArg41) ==
  var1'
      \in Head([
        <<{var1}>> EXCEPT
          ![[
            [ terminalArg47 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |-> 1 ]
              EXCEPT
              ![CASE LET (*
                  @type: ((MODEL, { field9: MODEL }) => Bool);
                *)
                LocalOp45(parameter43, parameter44) ==
                  [
                    terminalArg46 \in
                      { [field10 |-> "1", field11 |-> TRUE],
                        [field10 |-> "2", field11 |-> FALSE],
                        [field10 |-> "3", field11 |-> TRUE] } |->
                      FALSE
                  ][
                    [field10 |-> "", field11 |-> FALSE]
                  ]
                IN
                FALSE
                  -> var1] =
                1
          ][
            "default_OF_MODEL"
          ]
            * 1] =
            { "value1_OF_MODEL", "value2_OF_MODEL" }
      ])
    /\ UNCHANGED var0

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { <<<<"1", "2", "3">>>>[1],
        (Tail(<<"1", "2", "3">>)
          \o (LET (*
            @type: ((Int, Bool) => Seq(Str));
          *)
          LocalOp50(parameter48, parameter49) ==
            [
              [
                <<<<"1", "2", "3">>, { "value1_OF_MODEL", "value2_OF_MODEL" }>> EXCEPT
                  ![1] = <<"1", "2", "3">>
              ] EXCEPT
                ![1] = <<"1", "2", "3">>
            ][
              1
            ]
          IN
          <<"1", "2", "3">>)),
        <<"1", "2", "3">>,
        <<"1", "2", "3">>,
        <<"1", "2", "3">> }
    /\ var1 = "default_OF_MODEL"
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ ((\A q51 \in { (IF ([
              [ terminalArg54 \in { "1", "2", "3" } |-> FALSE ] EXCEPT
                !["z"] =
                  [ terminalArg52 \in { 1, 2, 3 } |-> "" ][
                    (-Head(<<
                      <<1, 2, 3>>, <<
                        [ terminalArg53 \in { "1", "2", "3" } |-> "" ], 1
                      >>
                    >>[
                      1
                    ])
                      - 1)
                  ]
                    = ""
            ]
              /= [ terminalArg55 \in { "1", "2", "3" } |-> FALSE ])
              = FALSE
            THEN [
              terminalArg56 \in { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} } |->
                <<
                  FALSE, <<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE, [field12 |->
                      <<TRUE, FALSE>>], [
                    terminalArg57 \in { {1}, {2}, {3} } |->
                      <<"">>
                  ], "", <<1>>
                >>
            ]
            ELSE [
              terminalArg58 \in { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} } |->
                <<
                  FALSE, <<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE, [field12 |->
                      <<TRUE, FALSE>>], [
                    terminalArg59 \in { {1}, {2}, {3} } |->
                      <<"">>
                  ], "", <<1>>
                >>
            ])[
              { "value1_OF_MODEL", "value2_OF_MODEL" }
            ][
              7
            ][
              1
            ],
            1,
            1,
            1 }:
            FALSE))
        /\ var0' = <<"1", "2", "3">>
        /\ UNCHANGED var1
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*@type: ((Int) => Int); *) LocalOp7(parameter6) == parameter6 IN
  LET (*@type: (() => Int); *) LocalOp8 == step IN
  LET (*
    @type: (() => Set(((Int -> Str) -> { field8: Bool })));
  *)
  LocalOp9 ==
    (LET (*
      @type: ((Seq(Bool), MODEL) => Seq(Set(((Int -> Str) -> { field8: Bool }))));
    *)
    LocalOp12(parameter10, parameter11) ==
      <<
        {<<
          [
            terminalArg13 \in
              { [ indexedArg14 \in {1} |-> "1" ],
                [ indexedArg15 \in {2} |-> "2" ],
                [ indexedArg16 \in {3} |-> "3" ] } |->
              [field8 |-> FALSE]
          ]
        >>[
          1
        ]}, (Head(<<
          <<
            {[
              indexedArg17 \in {[ indexedArg18 \in {1} |-> "1" ]} |->
                [field8 |-> TRUE]
            ]}
          >>, <<
            {[
              indexedArg19 \in {[ indexedArg20 \in {2} |-> "2" ]} |->
                [field8 |-> FALSE]
            ]}
          >>, <<
            {[
              indexedArg21 \in {[ indexedArg22 \in {3} |-> "3" ]} |->
                [field8 |-> TRUE]
            ]}
          >>
        >>))[
          1
        ], { [
            indexedArg23 \in {[ indexedArg24 \in {1} |-> "1" ]} |->
              [field8 |-> TRUE]
          ],
          [
            indexedArg25 \in {[ indexedArg26 \in {2} |-> "2" ]} |->
              [field8 |-> FALSE]
          ],
          [
            indexedArg27 \in {[ indexedArg28 \in {3} |-> "3" ]} |->
              [field8 |-> TRUE]
          ] }, { [
            indexedArg29 \in {[ indexedArg30 \in {1} |-> "1" ]} |->
              [field8 |-> TRUE]
          ],
          [
            indexedArg31 \in {[ indexedArg32 \in {2} |-> "2" ]} |->
              [field8 |-> FALSE]
          ],
          [
            indexedArg33 \in {[ indexedArg34 \in {3} |-> "3" ]} |->
              [field8 |-> TRUE]
          ] }
      >>
    IN
    Head(<<
      {[
        indexedArg35 \in {[ indexedArg36 \in {1} |-> "1" ]} |->
          [field8 |-> TRUE]
      ]}, {[
        indexedArg37 \in {[ indexedArg38 \in {2} |-> "2" ]} |->
          [field8 |-> FALSE]
      ]}, {[
        indexedArg39 \in {[ indexedArg40 \in {3} |-> "3" ]} |->
          [field8 |-> TRUE]
      ]}
    >>))
  IN
  1)
    < step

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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
