------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: (Bool -> { field1: Str, field2: MODEL, field3: Bool }) };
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
      \in {
        ([field0 |->
            [
              terminalArg4 \in { TRUE, FALSE } |->
                [field1 |-> mapped2,
                  field2 |-> "default_OF_MODEL",
                  field3 |-> FALSE]
            ]]):
          mapped1 \in { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> },
          mapped2 \in { "1", "2", "3" },
          mapped3 \in
            { <<<<{"value1_OF_MODEL"}, "1">>>>,
              <<<<{"value2_OF_MODEL"}, "2">>>>,
              <<<<{"value3_OF_MODEL"}, "3">>>> }
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in ({
        filtered6 \in
          (IF FALSE => FALSE
          THEN [field5 |-> { "1", "2", "3" },
            field6 |-> 1,
            field7 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
            field8 |-> <<<<1, 2, 3>>>>,
            field9 |-> FALSE,
            field10 |->
              [
                terminalArg7 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ]]
          ELSE [field5 |-> { "1", "2", "3" },
            field6 |-> 1,
            field7 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
            field8 |-> <<<<1, 2, 3>>>>,
            field9 |-> FALSE,
            field10 |->
              [
                terminalArg8 \in { 1, 2, 3 } |->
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
                [
                  terminalArg9 \in { TRUE, FALSE } |->
                    [field1 |-> "",
                      field2 |-> "default_OF_MODEL",
                      field3 |-> FALSE]
                ]]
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
