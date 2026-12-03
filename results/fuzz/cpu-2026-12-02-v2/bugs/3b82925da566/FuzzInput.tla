------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set({ field0: Bool });
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Str);
*)
Op1 == ""

(*
  @type: (() => Bool);
*)
Act4 ==
  var0' = { [field0 |-> TRUE], [field0 |-> FALSE] }
    \/ var0' = { [field0 |-> TRUE], [field0 |-> FALSE] }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in [
        terminalArg5 \in { TRUE, FALSE } |->
          { {[field0 |-> TRUE]}, {[field0 |-> FALSE]} }
      ][
        FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in { [
          indexedArg7 \in {<<{1}, [field1 |-> "1"]>>} |->
            TRUE
        ],
        [ indexedArg8 \in {<<{2}, [field1 |-> "2"]>>} |-> FALSE ],
        [ indexedArg9 \in {<<{3}, [field1 |-> "3"]>>} |-> TRUE ] }:
        step < 5
          /\ var0' = { [field0 |-> TRUE], [field0 |-> FALSE] }
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*@type: ((Seq(Bool)) => Bool); *) LocalOp3(parameter2) == FALSE IN FALSE)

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
Prop == []TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
