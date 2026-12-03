------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Seq(Str));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((({ field0: Bool } -> (Int -> Bool)), (MODEL -> Set(Bool))) => MODEL)) => Bool);
*)
Op2(parameter1(_, _)) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { {
          filtered4 \in
            { [
                (IF (LET (*
                  @type: ((({ field0: Bool } -> (Int -> Bool)), (MODEL -> Set(Bool))) => MODEL);
                *)
                Lambda7(parameter5, parameter6) == "default_OF_MODEL"
                IN
                Op2(Lambda7))
                THEN <<"1", "2", "3">>
                ELSE <<"1", "2", "3">>) EXCEPT
                  ![1] = ""
              ],
              <<"1", "2", "3">>,
              <<"1", "2", "3">>,
              <<"1", "2", "3">> }:
            FALSE
        },
        { <<"1">>, <<"2">>, <<"3">> } }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          = {
            (<<"1", "2", "3">>):
              mapped8 \in { 1, 2, 3 },
              mapped9 \in { 1, 2, 3 },
              mapped10 \in { 1, 2, 3 },
              mapped11 \in
                { [field4 |-> 1,
                    field5 |-> TRUE,
                    field6 |-> [field7 |-> <<1, "value1_OF_MODEL">>],
                    field8 |-> <<[field9 |-> 1]>>,
                    field10 |->
                      [ indexedArg12 \in {[field11 |-> TRUE]} |-> TRUE ],
                    field12 |-> <<<<TRUE>>>>,
                    field13 |-> TRUE],
                  [field4 |-> 2,
                    field5 |-> FALSE,
                    field6 |-> [field7 |-> <<2, "value2_OF_MODEL">>],
                    field8 |-> <<[field9 |-> 2]>>,
                    field10 |->
                      [ indexedArg13 \in {[field11 |-> FALSE]} |-> FALSE ],
                    field12 |-> <<<<FALSE>>>>,
                    field13 |-> FALSE],
                  [field4 |-> 3,
                    field5 |-> TRUE,
                    field6 |-> [field7 |-> <<3, "value3_OF_MODEL">>],
                    field8 |-> <<[field9 |-> 3]>>,
                    field10 |->
                      [ indexedArg14 \in {[field11 |-> TRUE]} |-> TRUE ],
                    field12 |-> <<<<TRUE>>>>,
                    field13 |-> TRUE] }
          }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  IF \A q3 \in { { <<
        <<<<"1">>, <<"2">>, <<"3">>>>, <<
          [field1 |-> "value1_OF_MODEL", field2 |-> 1, field3 |-> "1"], [field1 |->
              "value2_OF_MODEL",
            field2 |-> 2,
            field3 |-> "2"], [field1 |-> "value3_OF_MODEL",
            field2 |-> 3,
            field3 |-> "3"]
        >>
      >>[
        1
      ],
      <<<<"1">>, <<"2">>, <<"3">>>>,
      <<<<"1">>, <<"2">>, <<"3">>>>,
      <<<<"1">>, <<"2">>, <<"3">>>> },
    { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> },
    { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> } }:
    FALSE
  THEN FALSE
  ELSE FALSE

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
