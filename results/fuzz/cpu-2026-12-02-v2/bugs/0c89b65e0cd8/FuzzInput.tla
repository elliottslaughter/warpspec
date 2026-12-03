------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: (Int -> Bool);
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
Act1 ==
  var0' = [ terminalArg2 \in { 1, 2, 3 } |-> FALSE ]
    \/ var0' = [ terminalArg3 \in { 1, 2, 3 } |-> FALSE ]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = [
        [ terminalArg5 \in { 1, 2, 3 } |-> FALSE ] EXCEPT
          ![LET (*@type: (() => Int); *) LocalOp4 == 1 IN 1] = FALSE
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in {}: step < 5 /\ Act1 /\ step' = step + 1)
      \/ (step < 5
        /\ var0' = [ terminalArg7 \in { 1, 2, 3 } |-> FALSE ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == IF FALSE => FALSE THEN FALSE ELSE FALSE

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
