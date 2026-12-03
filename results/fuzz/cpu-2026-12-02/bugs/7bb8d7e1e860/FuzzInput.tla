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
            [ terminalArg10 \in { TRUE, FALSE } |-> [field1 |-> mapped8] ],
          field2 |-> [field3 |-> FALSE]]):
          mapped7 \in { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> },
          mapped8 \in { "1", "2", "3" },
          mapped9 \in
            { [field4 |-> <<{"value1_OF_MODEL"}, "1">>],
              [field4 |-> <<{"value2_OF_MODEL"}, "2">>],
              [field4 |-> <<{"value3_OF_MODEL"}, "3">>] }
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam11 \in ({
        filtered12 \in
          [field15 |->
              [field9 |-> { "1", "2", "3" },
                field10 |-> 1,
                field11 |-> { [field5 |-> 1], [field5 |-> 2], [field5 |-> 3] },
                field12 |-> <<<<1, 2, 3>>>>,
                field13 |-> FALSE,
                field14 |->
                  [
                    terminalArg13 \in
                      { [field6 |-> TRUE,
                          field7 |-> "value1_OF_MODEL",
                          field8 |-> 1],
                        [field6 |-> FALSE,
                          field7 |-> "value2_OF_MODEL",
                          field8 |-> 2],
                        [field6 |-> TRUE,
                          field7 |-> "value3_OF_MODEL",
                          field8 |-> 3] } |->
                      FALSE
                  ]]][
            "field15"
          ][
            "field11"
          ]:
          FALSE
      }
        \union { [field5 |-> 1], [field5 |-> 2], [field5 |-> 3] })
        \intersect { [field5 |-> 1], [field5 |-> 2], [field5 |-> 3] }:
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
    CHOOSE bound6 \in UNION ({ {<<"value1_OF_MODEL">>}, {<<"value2_OF_MODEL">>} }):
      FALSE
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
Prop == \E q15 \in { "value1_OF_MODEL", "value2_OF_MODEL" }: Head(<<FALSE>>)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
