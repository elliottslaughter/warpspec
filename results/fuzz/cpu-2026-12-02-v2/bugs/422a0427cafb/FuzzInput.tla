------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq({ field0: Bool });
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
Act5 == var0' = <<[field0 |-> TRUE], [field0 |-> FALSE]>>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = [
        (<<[field0 |-> TRUE], [field0 |-> FALSE]>>
          \o <<[field0 |-> TRUE], [field0 |-> FALSE]>>) EXCEPT
          ![1] = [field0 |-> FALSE]
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { (IF FALSE
            THEN <<[field0 |-> TRUE], [field0 |-> FALSE]>>
            ELSE var0),
            <<[field0 |-> TRUE], [field0 |-> FALSE]>>,
            var0,
            <<[field0 |-> TRUE], [field0 |-> FALSE]>>,
            var0,
            <<[field0 |-> TRUE], [field0 |-> FALSE]>>,
            var0 }
            \ { <<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>> }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [field1 |-> [field2 |-> [ terminalArg1 \in { 1, 2, 3 } |-> FALSE ]]]
    \in { [field1 |-> [field2 |-> [ indexedArg2 \in {1} |-> TRUE ]]],
      [field1 |-> [field2 |-> [ indexedArg3 \in {2} |-> FALSE ]]],
      [field1 |-> [field2 |-> [ indexedArg4 \in {3} |-> TRUE ]]] }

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
