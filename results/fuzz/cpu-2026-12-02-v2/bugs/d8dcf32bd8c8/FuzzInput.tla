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
  @type: (() => (Int -> Bool));
*)
Op1 == [ terminalArg2 \in { 1, 2, 3 } |-> FALSE ]

(*
  @type: (({ field1: { field2: Bool } }) => Bool);
*)
Act5(actionArg4) == var0' = <<[field0 |-> TRUE], [field0 |-> FALSE]>>

(*
  @type: (() => Bool);
*)
Init ==
  var0 = SubSeq((Tail(<<[field0 |-> TRUE], [field0 |-> FALSE]>>)), 1, 1)
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in (CASE CHOOSE bound6 \in { TRUE, FALSE }: bound6
              -> { <<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>> })
            \intersect { <<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>> }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \A q3 \in <<{1}, {2}, {3}>>[step]: FALSE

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
  { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }
    \in { {<<"value1_OF_MODEL">>}, {<<"value2_OF_MODEL">>} }

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
