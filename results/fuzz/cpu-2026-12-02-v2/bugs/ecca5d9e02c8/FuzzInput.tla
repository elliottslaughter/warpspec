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
  @type: (() => <<(Str -> <<Int>>), <<Seq(MODEL)>>, MODEL, Bool>>);
*)
Op1 ==
  <<
    [ terminalArg2 \in { "1", "2", "3" } |-> <<1>> ], <<
      <<"value1_OF_MODEL", "value2_OF_MODEL">>
    >>, "default_OF_MODEL", FALSE
  >>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {
        ([field0 |->
            [ terminalArg9 \in { TRUE, FALSE } |-> [field1 |-> mapped7] ],
          field2 |-> [field3 |-> FALSE]]):
          mapped6 \in { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> },
          mapped7 \in { "1", "2", "3" },
          mapped8 \in
            { <<<<{"value1_OF_MODEL"}, "1">>>>,
              <<<<{"value2_OF_MODEL"}, "2">>>>,
              <<<<{"value3_OF_MODEL"}, "3">>>> }
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam10 \in ({
        filtered11 \in
          [
            terminalArg12 \in { TRUE, FALSE } |->
              [field8 |-> { "1", "2", "3" },
                field9 |-> 1,
                field10 |-> <<<<1, 2, 3>>>>,
                field11 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
                field12 |-> FALSE,
                field13 |->
                  [
                    terminalArg13 \in
                      { [field5 |-> TRUE,
                          field6 |-> "value1_OF_MODEL",
                          field7 |-> 1],
                        [field5 |-> FALSE,
                          field6 |-> "value2_OF_MODEL",
                          field7 |-> 2],
                        [field5 |-> TRUE,
                          field6 |-> "value3_OF_MODEL",
                          field7 |-> 3] } |->
                      { "1", "2", "3" }
                  ]]
          ][
            FALSE
          ][
            "field11"
          ]:
          FALSE
      }
        \union { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] })
        \intersect { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] }:
        step < 5
          /\ var0'
            = [field0 |->
                [ terminalArg14 \in { TRUE, FALSE } |-> [field1 |-> ""] ],
              field2 |-> [field3 |-> FALSE]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*
    @type: ((((Seq(Int) -> MODEL) -> Int), MODEL) => Seq(MODEL));
  *)
  LocalOp5(parameter3, parameter4) ==
    IF FALSE
    THEN <<"value1_OF_MODEL", "value2_OF_MODEL">>
    ELSE <<"value1_OF_MODEL", "value2_OF_MODEL">>
  IN
  step)
    % 1
    <= step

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
Prop ==
  \E q15 \in { "value1_OF_MODEL", "value2_OF_MODEL" }:
    Head(<<
      <<FALSE, [field14 |-> "", field15 |-> <<q15, FALSE>>, field16 |-> ""]>>[1]
    >>)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
