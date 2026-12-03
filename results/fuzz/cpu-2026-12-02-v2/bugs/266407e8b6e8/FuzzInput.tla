------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Str, field1: { field2: Bool } };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((<<Set(Int)>>, ((Bool) => Bool)) => Bool);
*)
Op3(parameter1, parameter2(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { [
          <<
            [field0 |-> "1", field1 |-> [field2 |-> TRUE]], [field0 |-> "2",
              field1 |-> [field2 |-> FALSE]], [field0 |-> "3",
              field1 |-> [field2 |-> TRUE]]
          >> EXCEPT
            ![1] = [field0 |-> "", field1 |-> [field2 |-> FALSE]]
        ][
          1
        ],
        [field0 |-> "", field1 |-> [field2 |-> FALSE]],
        [field0 |-> "", field1 |-> [field2 |-> FALSE]] }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (var0' = [field0 |-> "", field1 |-> [field2 |-> FALSE]]
          \/ var0'
            \in {[field0 |->
                CASE LET (*@type: (() => Bool); *) LocalOp9 == FALSE IN FALSE
                    -> "",
              field1 |-> [field2 |-> FALSE]]})
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  IF (LET (*@type: ((Bool) => Bool); *) Lambda8(parameter7) == parameter7 IN
  Op3((IF \A q4 \in LET (*
    @type: ((Bool) => Set(Int));
  *)
  LocalOp6(parameter5) == { 1, 2, 3 }
  IN
  { 1, 2, 3 }:
    FALSE
  THEN <<{ 1, 2, 3 }>>
  ELSE <<{ 1, 2, 3 }>>), Lambda8))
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
