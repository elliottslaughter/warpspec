------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<Bool>>;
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
Op1 == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = [field1 |-> <<FALSE>>]["field1"] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in Head(<<
        {<<[ indexedArg5 \in {"1"} |-> "1" ]>>}, {<<
          [ indexedArg6 \in {"2"} |-> "2" ]
        >>}, {<<[ indexedArg7 \in {"3"} |-> "3" ]>>}
      >>):
        step < 5 /\ var0' = <<FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*@type: (({ field0: Bool }) => Bool); *) LocalOp3(parameter2) == FALSE IN
  FALSE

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
Prop == (FALSE => FALSE) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
