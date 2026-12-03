------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Str, <<Str, Bool, <<Int>>, ((MODEL -> Bool) -> Set(MODEL)), { field6: Seq(Bool), field7: Int, field8: MODEL }, Bool, Seq(MODEL)>>) => Bool);
*)
Act13(actionArg11, actionArg12) == var0' = FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam14 \in CHOOSE bound15 \in (IF IF Head([
        (CASE var0
            -> Head([
              <<
                <<
                  1, <<[ indexedArg16 \in {"value1_OF_MODEL"} |-> 1 ]>>, [field11 |->
                      [field9 |-> {TRUE}, field10 |-> <<"1">>],
                    field12 |-> {[ indexedArg17 \in {TRUE} |-> 1 ]},
                    field13 |-> "value1_OF_MODEL",
                    field14 |-> <<"1", 1>>]
                >>, <<
                  2, <<[ indexedArg18 \in {"value2_OF_MODEL"} |-> 2 ]>>, [field11 |->
                      [field9 |-> {FALSE}, field10 |-> <<"2">>],
                    field12 |-> {[ indexedArg19 \in {FALSE} |-> 2 ]},
                    field13 |-> "value2_OF_MODEL",
                    field14 |-> <<"2", 2>>]
                >>, <<
                  3, <<[ indexedArg20 \in {"value3_OF_MODEL"} |-> 3 ]>>, [field11 |->
                      [field9 |-> {TRUE}, field10 |-> <<"3">>],
                    field12 |-> {[ indexedArg21 \in {TRUE} |-> 3 ]},
                    field13 |-> "value3_OF_MODEL",
                    field14 |-> <<"3", 3>>]
                >>
              >> EXCEPT
                ![1] =
                  <<
                    1, <<
                      [ indexedArg22 \in {"value1_OF_MODEL"} |-> 1 ], [
                        indexedArg23 \in {"value2_OF_MODEL"} |->
                          2
                      ], [ indexedArg24 \in {"value3_OF_MODEL"} |-> 3 ]
                    >>, [field11 |->
                        [field9 |-> { TRUE, FALSE },
                          field10 |-> <<"1", "2", "3">>],
                      field12 |->
                        { [ indexedArg25 \in {TRUE} |-> 1 ],
                          [ indexedArg26 \in {FALSE} |-> 2 ],
                          [ indexedArg27 \in {TRUE} |-> 3 ] },
                      field13 |-> "default_OF_MODEL",
                      field14 |-> <<"", 1>>]
                  >>
            ]))[
          3
        ][
          "field11"
        ][
          "field10"
        ] EXCEPT
          ![1] = ""
      ])
        \notin { "1", "2", "3" }
      THEN FALSE
      ELSE var0
      THEN [ terminalArg28 \in { TRUE, FALSE } |-> { {TRUE}, {FALSE} } ]
      ELSE [ terminalArg29 \in { TRUE, FALSE } |-> { {TRUE}, {FALSE} } ])[
        FALSE
      ]:
        var0:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  { (CHOOSE bound1 \in { [field3 |->
          <<
            [ indexedArg2 \in {"1"} |-> 1 ], [ indexedArg3 \in {"2"} |-> 2 ], [
              indexedArg4 \in {"3"} |->
                3
            ]
          >>,
        field4 |-> [field2 |-> <<"", [field0 |-> step, field1 |-> 1]>>],
        field5 |-> step],
      [field3 |->
          <<
            [ indexedArg5 \in {"1"} |-> 1 ], [ indexedArg6 \in {"2"} |-> 2 ], [
              indexedArg7 \in {"3"} |->
                3
            ]
          >>,
        field4 |-> [field2 |-> <<"", [field0 |-> 1, field1 |-> step]>>],
        field5 |-> 1],
      [field3 |->
          <<
            [ indexedArg8 \in {"1"} |-> 1 ], [ indexedArg9 \in {"2"} |-> 2 ], [
              indexedArg10 \in {"3"} |->
                3
            ]
          >>,
        field4 |-> [field2 |-> <<"", [field0 |-> step, field1 |-> 1]>>],
        field5 |-> step] }:
      var0)[
      "field4"
    ][
      "field2"
    ][
      2
    ],
    [field0 |-> 1, field1 |-> step],
    [field0 |-> 1, field1 |-> step],
    [field0 |-> 1, field1 |-> step],
    [field0 |-> 1, field1 |-> step],
    [field0 |-> 1, field1 |-> step] }
    \subseteq { [field0 |-> 1, field1 |-> 1],
      [field0 |-> 2, field1 |-> 2],
      [field0 |-> 3, field1 |-> 3] }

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
