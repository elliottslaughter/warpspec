------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(MODEL);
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
Act1 == var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>

(*
  @type: ((Bool, ((Str, (<<Bool, MODEL>> -> MODEL), Bool) => Set(Set(Int)))) => Bool);
*)
Act4(actionArg2, actionArg3(_, _, _)) == var0' = var0 \o <<>>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (CASE {}
          \subseteq { (IF \E q5 \in {}: q5
            THEN [
              arg6 \in
                { (LET (*
                    @type: (() => <<Bool>>);
                  *)
                  LocalOp7 ==
                    LET (*
                      @type: ((MODEL, Bool) => <<Bool>>);
                    *)
                    LocalOp10(parameter8, parameter9) == <<parameter9>>
                    IN
                    <<FALSE>>
                  IN
                  <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE>>),
                  <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE>>,
                  <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE>>,
                  <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE>>,
                  <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, FALSE>> } |->
                ""
            ]
            ELSE [
              terminalArg11 \in
                { <<<<"value1_OF_MODEL">>, TRUE>>,
                  <<<<"value2_OF_MODEL">>, FALSE>> } |->
                ""
            ]),
            [
              terminalArg12 \in
                { <<<<"value1_OF_MODEL">>, TRUE>>,
                  <<<<"value2_OF_MODEL">>, FALSE>> } |->
                ""
            ] }
          -> <<"value1_OF_MODEL", "value2_OF_MODEL">>)
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in [
            (Head((Append(<<
              [
                <<>> EXCEPT
                  ![1 % 2] =
                    LET (*
                      @type: (() => <<<<{ field1: (Set({ field0: Seq(Bool) }) -> Seq(Set(Seq(MODEL)))) }>>>>);
                    *)
                    LocalOp13 ==
                      <<
                        <<
                          [field1 |->
                              [
                                terminalArg14 \in
                                  { {[field0 |-> <<TRUE>>]},
                                    {[field0 |-> <<FALSE>>]} } |->
                                  <<
                                    {<<"value1_OF_MODEL">>}, {<<
                                      "value2_OF_MODEL"
                                    >>}
                                  >>
                              ]]
                        >>
                      >>
                    IN
                    LET (*
                      @type: ((Str, Bool) => <<<<{ field1: (Set({ field0: Seq(Bool) }) -> Seq(Set(Seq(MODEL)))) }>>>>);
                    *)
                    LocalOp17(parameter15, parameter16) == LocalOp13
                    IN
                    LET (*
                      @type: (() => Set((MODEL -> Bool)));
                    *)
                    LocalOp18 ==
                      LET (*
                        @type: ((Seq(Bool), Bool, Str) => Set((MODEL -> Bool)));
                      *)
                      LocalOp22(parameter19, parameter20, parameter21) == {}
                      IN
                      {
                        filtered23 \in
                          {
                            ([
                              terminalArg36 \in
                                { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                                FALSE
                            ]):
                              mapped24 \in
                                [
                                  [
                                    terminalArg26 \in
                                      { <<
                                          [field3 |->
                                              [
                                                indexedArg27 \in {TRUE} |->
                                                  "1"
                                              ]]
                                        >>,
                                        <<
                                          [field3 |->
                                              [
                                                indexedArg28 \in {FALSE} |->
                                                  "2"
                                              ]]
                                        >>,
                                        <<
                                          [field3 |->
                                              [
                                                indexedArg29 \in {TRUE} |->
                                                  "3"
                                              ]]
                                        >> } |->
                                      { <<"1", [field2 |-> <<TRUE, 1>>], TRUE>>,
                                        <<
                                          "2", [field2 |-> <<FALSE, 2>>], FALSE
                                        >>,
                                        <<"3", [field2 |-> <<TRUE, 3>>], TRUE>> }
                                  ] EXCEPT
                                    ![<<
                                      [field3 |->
                                          [ indexedArg30 \in {TRUE} |-> "1" ]], [field3 |->
                                          [ indexedArg31 \in {FALSE} |-> "2" ]],
                                      [field3 |->
                                          [ indexedArg32 \in {TRUE} |-> "3" ]]
                                    >>] =
                                      { <<"1", [field2 |-> <<TRUE, 1>>], TRUE>>,
                                        <<
                                          "2", [field2 |-> <<FALSE, 2>>], FALSE
                                        >>,
                                        <<"3", [field2 |-> <<TRUE, 3>>], TRUE>> }
                                ][
                                  <<
                                    [field3 |->
                                        [ indexedArg33 \in {TRUE} |-> "1" ]], [field3 |->
                                        [ indexedArg34 \in {FALSE} |-> "2" ]], [field3 |->
                                        [ indexedArg35 \in {TRUE} |-> "3" ]]
                                  >>
                                ],
                              mapped25 \in
                                { "value1_OF_MODEL", "value2_OF_MODEL" }
                          }:
                          FALSE
                      }
                    IN
                    <<
                      <<
                        [field1 |->
                            [
                              terminalArg37 \in
                                { {[field0 |-> <<TRUE>>]},
                                  {[field0 |-> <<FALSE>>]} } |->
                                <<
                                  {<<"value1_OF_MODEL">>}, {<<
                                    "value2_OF_MODEL"
                                  >>}
                                >>
                            ]]
                      >>
                    >>
              ][
                1
              ]
            >>, <<
              <<
                [field1 |->
                    [
                      terminalArg38 \in
                        { {[field0 |-> <<TRUE>>]}, {[field0 |-> <<FALSE>>]} } |->
                        <<{<<"value1_OF_MODEL">>}, {<<"value2_OF_MODEL">>}>>
                    ]]
              >>
            >>)))) EXCEPT
              ![1] =
                <<
                  [field1 |->
                      [
                        terminalArg39 \in
                          { {[field0 |-> <<TRUE>>]}, {[field0 |-> <<FALSE>>]} } |->
                          <<{<<"value1_OF_MODEL">>}, {<<"value2_OF_MODEL">>}>>
                      ]]
                >>
          ][
            1
          ][
            1
          ][
            "field1"
          ][
            { [field0 |-> <<TRUE>>], [field0 |-> <<FALSE>>] }
          ][
            1
          ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == ENABLED (<<TRUE, FALSE>>[step])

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
