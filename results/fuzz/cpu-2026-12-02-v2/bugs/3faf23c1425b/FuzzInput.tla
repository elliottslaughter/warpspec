------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (((({ field0: Bool, field1: Str }) => <<<<Str, MODEL, MODEL, Bool>>, Seq(Bool)>>), MODEL) => Bool);
*)
Act3(actionArg1(_), actionArg2) == var0' \in { var0, "", var0, "", var0, "" }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in (LET (*
        @type: (() => Set(Str));
      *)
      LocalOp4 ==
        { (LET (*
            @type: ((<<Int, Str, Bool>>) => Bool);
          *)
          LocalOp6(parameter5) == FALSE
          IN
          ""),
          "",
          "",
          "",
          "" }
          \intersect { "1", "2", "3" }
      IN
      { "1", "2", "3" })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam7 \in {(LET (*
        @type: (() => <<Str, Str>>);
      *)
      LocalOp8 ==
        Head((Head(<<
          ((IF (CASE (IF FALSE
            THEN [field2 |-> [field3 |-> "default_OF_MODEL"], field4 |-> 1]
            ELSE [field2 |-> [field3 |-> "default_OF_MODEL"], field4 |-> 1])
              \in { [field2 |-> [field3 |-> "value1_OF_MODEL"], field4 |-> 1],
                [field2 |-> [field3 |-> "value2_OF_MODEL"], field4 |-> 2],
                [field2 |-> [field3 |-> "value3_OF_MODEL"], field4 |-> 3] }
              -> <<
                FALSE, [
                  terminalArg9 \in { <<<<"1">>>>, <<<<"2">>>>, <<<<"3">>>> } |->
                    <<TRUE, FALSE>>
                ]
              >>)[
            2
          ][
            <<<<var0>>>>
          ][
            1
          ]
          THEN <<<<"1", "1">>, <<"2", "2">>, <<"3", "3">>>>
          ELSE <<<<"1", "1">>, <<"2", "2">>, <<"3", "3">>>>)
            \o <<<<"1", "1">>, <<"2", "2">>, <<"3", "3">>>>), <<
            <<"1", "1">>, <<"2", "2">>, <<"3", "3">>
          >>, <<<<"1", "1">>, <<"2", "2">>, <<"3", "3">>>>, <<
            <<"1", "1">>, <<"2", "2">>, <<"3", "3">>
          >>, <<<<"1", "1">>, <<"2", "2">>, <<"3", "3">>>>, <<
            <<"1", "1">>, <<"2", "2">>, <<"3", "3">>
          >>
        >>)))
      IN
      "")}:
        step < 5 /\ var0' = "" /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == Head((Tail(<<TRUE, FALSE>>)))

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
