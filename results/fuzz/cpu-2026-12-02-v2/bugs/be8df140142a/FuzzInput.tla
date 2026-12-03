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
      = Head(<<
        [field0 |-> [ indexedArg6 \in {TRUE} |-> [field1 |-> "1"] ],
          field2 |-> [field3 |-> TRUE]], [field0 |->
            [ indexedArg7 \in {FALSE} |-> [field1 |-> "2"] ],
          field2 |-> [field3 |-> FALSE]], [field0 |->
            [ indexedArg8 \in {TRUE} |-> [field1 |-> "3"] ],
          field2 |-> [field3 |-> TRUE]]
      >>)
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam9 \in ({
        filtered10 \in
          (IF <<FALSE>>[1]
          THEN [field5 |-> { "1", "2", "3" },
            field6 |-> 1,
            field7 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
            field8 |-> <<<<1, 2, 3>>>>,
            field9 |-> FALSE,
            field10 |->
              [
                terminalArg11 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ]]
          ELSE [field5 |-> { "1", "2", "3" },
            field6 |-> 1,
            field7 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
            field8 |-> <<<<1, 2, 3>>>>,
            field9 |-> FALSE,
            field10 |->
              [
                terminalArg12 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ]])[
            "field7"
          ]:
          FALSE
      }
        \union { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] })
        \intersect { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] }:
        step < 5
          /\ var0'
            = [field0 |->
                [ terminalArg13 \in { TRUE, FALSE } |-> [field1 |-> ""] ],
              field2 |-> [field3 |-> FALSE]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*
    @type: ((((Set(Int) -> MODEL) -> Int), MODEL) => Seq(MODEL));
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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
