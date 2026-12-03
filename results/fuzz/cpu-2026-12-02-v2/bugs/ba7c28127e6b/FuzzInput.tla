------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set({ field0: <<Int, MODEL, Str, Int>> });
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
      \in (IF [field1 |-> 1, field2 |-> "", field3 |-> FALSE]["field3"]
      THEN {{}}
      ELSE { {[field0 |-> <<1, "value1_OF_MODEL", "1", 1>>]},
        {[field0 |-> <<2, "value2_OF_MODEL", "2", 2>>]},
        {[field0 |-> <<3, "value3_OF_MODEL", "3", 3>>]} })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = { (LET (*
              @type: (() => { field4: { field0: <<Int, MODEL, Str, Int>> } });
            *)
            LocalOp1 ==
              Head((SubSeq((Tail((Head(((LET (*
                @type: ((Bool, Int, Int) => Int);
              *)
              LocalOp5(parameter2, parameter3, parameter4) ==
                (LET (*
                  @type: ((Str) => <<Seq(Set(Int)), Int>>);
                *)
                LocalOp7(parameter6) ==
                  CASE parameter4 < 3
                      -> IF {}
                        \subseteq DOMAIN ([field6 |-> "default_OF_MODEL"])
                      THEN <<<<{1}, {2}, {3}>>, parameter3>>
                      ELSE Head((CASE CHOOSE bound8 \in {(CHOOSE bound9 \in { (Head((CASE Head((Tail((Append((CHOOSE bound10 \in
                              { (Append((Head((IF parameter2
                                THEN <<<<TRUE>>>>
                                ELSE <<<<TRUE>>>>))), FALSE)),
                                [
                                  <<
                                    [
                                      terminalArg11 \in {{[field7 |-> TRUE]}} |->
                                        <<TRUE>>
                                    ]
                                  >>[
                                    1
                                  ] EXCEPT
                                    ![{[field7 |-> parameter2]}] =
                                      Head(<<<<TRUE>>>>)
                                ][
                                  ({[field7 |-> FALSE]}
                                    \union {[field7 |-> parameter2]})
                                ],
                                (LET (*
                                  @type: (() => Seq(Bool));
                                *)
                                LocalOp12 ==
                                  Tail([ <<TRUE>> EXCEPT ![parameter4] = FALSE ])
                                IN
                                CASE parameter2 -> <<TRUE>>),
                                <<TRUE>>,
                                <<TRUE>>,
                                <<TRUE>>,
                                <<TRUE>> }:
                                FALSE), parameter2)))))
                              -> <<TRUE, FALSE>>))),
                          FALSE,
                          parameter2 }:
                          FALSE)}:
                          bound8
                          -> <<<<<<{1}>>, 1>>, <<<<{2}>>, 2>>, <<<<{3}>>, 3>>>>))
                IN
                <<<<{1}, {2}, {3}>>, 1>>)[
                  2
                ]
              IN
              Head(<<
                <<
                  [field5 |->
                      <<
                        [field4 |->
                            [field0 |-> <<1, "value1_OF_MODEL", "1", 1>>]]
                      >>]
                >>, <<
                  [field5 |->
                      <<
                        [field4 |->
                            [field0 |-> <<2, "value2_OF_MODEL", "2", 2>>]]
                      >>]
                >>, <<
                  [field5 |->
                      <<
                        [field4 |->
                            [field0 |-> <<3, "value3_OF_MODEL", "3", 3>>]]
                      >>]
                >>
              >>)))))[
                "field5"
              ])), 1, 1)))
            IN
            [field4 |-> [field0 |-> <<1, "default_OF_MODEL", "", 1>>]])[
              "field4"
            ],
            [field0 |-> <<1, "default_OF_MODEL", "", 1>>],
            [field0 |-> <<1, "default_OF_MODEL", "", 1>>] }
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
