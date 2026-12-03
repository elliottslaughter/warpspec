------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Set(Str), field1: Seq(Bool) };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((<<Seq(<<MODEL>>), { field3: (Int -> MODEL), field4: { field5: Bool } }>>) => Bool);
*)
Act3(actionArg2) ==
  var0' = [field0 |-> { "1", "2", "3" }, field1 |-> <<TRUE, FALSE>>]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = [field0 |-> {(Head(<<<<"1", "2", "3">>>>[1]))},
        field1 |-> <<TRUE, FALSE>>]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {(Head(<<
        <<
          <<"1", [field6 |-> <<"1">>]>>, <<"2", [field6 |-> <<"2">>]>>, <<
            "3", [field6 |-> <<"3">>]
          >>
        >>
      >>[
        1
      ][
        1
      ][
        2
      ][
        "field6"
      ]))}:
        step < 5
          /\ var0' = [field0 |-> { "1", "2", "3" }, field1 |-> <<TRUE, FALSE>>]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (IF (LET (*@type: (() => Seq(Bool)); *) LocalOp1 == <<TRUE, FALSE>> IN
  Head(<<TRUE, FALSE>>))
  THEN [field2 |-> <<{1}, {2}, {3}>>]
  ELSE [field2 |-> <<{1}, {2}, {3}>>])
    /= [field2 |-> <<{1}, {2}, {3}>>]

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
