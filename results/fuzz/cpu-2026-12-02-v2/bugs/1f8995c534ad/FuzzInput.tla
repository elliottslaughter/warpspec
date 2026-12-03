------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: ((Seq(Str) -> (Bool -> Bool)) -> Bool);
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
Act1 ==
  var0'
    = [
      terminalArg2 \in
        { [ indexedArg3 \in {<<"1">>} |-> [ indexedArg4 \in {TRUE} |-> TRUE ] ],
          [
            indexedArg5 \in {<<"2">>} |->
              [ indexedArg6 \in {FALSE} |-> FALSE ]
          ],
          [ indexedArg7 \in {<<"3">>} |-> [ indexedArg8 \in {TRUE} |-> TRUE ] ] } |->
        FALSE
    ]

(*
  @type: (() => Bool);
*)
Act9 == Act1

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*
        @type: ((Str, Bool, Str, Bool) => ((Seq(Str) -> (Bool -> Bool)) -> Bool));
      *)
      LocalOp14(parameter10, parameter11, parameter12, parameter13) ==
        [
          terminalArg15 \in
            { [
                indexedArg16 \in {<<"1">>} |->
                  [ indexedArg17 \in {TRUE} |-> TRUE ]
              ],
              [
                indexedArg18 \in {<<"2">>} |->
                  [ indexedArg19 \in {FALSE} |-> FALSE ]
              ],
              [
                indexedArg20 \in {<<"3">>} |->
                  [ indexedArg21 \in {TRUE} |-> TRUE ]
              ] } |->
            parameter11
        ]
      IN
      [
        terminalArg22 \in
          { [
              indexedArg23 \in {<<"1">>} |->
                [ indexedArg24 \in {TRUE} |-> TRUE ]
            ],
            [
              indexedArg25 \in {<<"2">>} |->
                [ indexedArg26 \in {FALSE} |-> FALSE ]
            ],
            [
              indexedArg27 \in {<<"3">>} |->
                [ indexedArg28 \in {TRUE} |-> TRUE ]
            ] } |->
          FALSE
      ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in [
            (IF Head((IF <<1, "default_OF_MODEL", FALSE>>[1] <= 1
              THEN <<TRUE, FALSE>>
              ELSE <<TRUE, FALSE>>))
            THEN <<
              { [
                  indexedArg29 \in
                    {[
                      indexedArg30 \in {<<"1">>} |->
                        [ indexedArg31 \in {TRUE} |-> TRUE ]
                    ]} |->
                    TRUE
                ],
                [
                  indexedArg32 \in
                    {[
                      indexedArg33 \in {<<"2">>} |->
                        [ indexedArg34 \in {FALSE} |-> FALSE ]
                    ]} |->
                    FALSE
                ],
                [
                  indexedArg35 \in
                    {[
                      indexedArg36 \in {<<"3">>} |->
                        [ indexedArg37 \in {TRUE} |-> TRUE ]
                    ]} |->
                    TRUE
                ] }
            >>
            ELSE <<
              { [
                  indexedArg38 \in
                    {[
                      indexedArg39 \in {<<"1">>} |->
                        [ indexedArg40 \in {TRUE} |-> TRUE ]
                    ]} |->
                    TRUE
                ],
                [
                  indexedArg41 \in
                    {[
                      indexedArg42 \in {<<"2">>} |->
                        [ indexedArg43 \in {FALSE} |-> FALSE ]
                    ]} |->
                    FALSE
                ],
                [
                  indexedArg44 \in
                    {[
                      indexedArg45 \in {<<"3">>} |->
                        [ indexedArg46 \in {TRUE} |-> TRUE ]
                    ]} |->
                    TRUE
                ] }
            >>) EXCEPT
              ![1] =
                { [
                    indexedArg47 \in
                      {[
                        indexedArg48 \in {<<"1">>} |->
                          [ indexedArg49 \in {TRUE} |-> TRUE ]
                      ]} |->
                      TRUE
                  ],
                  [
                    indexedArg50 \in
                      {[
                        indexedArg51 \in {<<"2">>} |->
                          [ indexedArg52 \in {FALSE} |-> FALSE ]
                      ]} |->
                      FALSE
                  ],
                  [
                    indexedArg53 \in
                      {[
                        indexedArg54 \in {<<"3">>} |->
                          [ indexedArg55 \in {TRUE} |-> TRUE ]
                      ]} |->
                      TRUE
                  ] }
          ][
            1
          ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  ENABLED (step'
      = Cardinality({ FALSE, <<FALSE>>[1], FALSE, FALSE, FALSE, FALSE }))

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
Prop == step >= [ <<step>> EXCEPT ![1] = -(step * 1) ][1]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
