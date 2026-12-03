------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<MODEL>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => { field0: Bool, field1: Bool });
*)
Op1 == [field0 |-> FALSE, field1 |-> FALSE]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = [
        <<<<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>>> EXCEPT
          ![1] = <<"default_OF_MODEL">>
      ][
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {}:
        \E actionParam5 \in {<<<<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>>>[1]}:
          step < 5 /\ var0' = actionParam5 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*
      @type: ((Bool) => { field2: Bool });
    *)
    LocalOp3(parameter2) == [field2 |-> parameter2]
    IN
    [field2 |-> FALSE])[
      "field2"
    ]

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
