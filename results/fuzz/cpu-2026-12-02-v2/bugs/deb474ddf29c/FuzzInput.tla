------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: { field1: Str } };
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
      = Head(<<
        [ [field0 |-> [field1 |-> ""]] EXCEPT !["field0"] = [field1 |-> ""] ], [field0 |->
            [field1 |-> ""]], [field0 |-> [field1 |-> ""]], [field0 |->
            [field1 |-> ""]]
      >>)
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in {""}:
        \E actionParam2 \in [field3 |-> { "1", "2", "3" },
          field4 |-> "default_OF_MODEL",
          field5 |->
            [
              terminalArg3 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                [field2 |-> 1]
            ],
          field6 |-> { TRUE, FALSE }][
          "field3"
        ]
          \ { "1", "2", "3" }:
          step < 5
            /\ var0' = [field0 |-> [field1 |-> actionParam1]]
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
