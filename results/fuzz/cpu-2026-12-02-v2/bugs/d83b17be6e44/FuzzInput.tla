------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Bool };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (((Bool -> Bool)) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act4 == var0' = [field0 |-> FALSE]

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { [field0 |-> FALSE], [field0 |-> FALSE], [field0 |-> FALSE] }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (IF { TRUE, FALSE } \in { {TRUE}, {FALSE} }
        THEN var0' = [field0 |-> FALSE]
        ELSE var0' = [field0 |-> FALSE])
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  Op2((CASE FALSE \in { TRUE, FALSE }
      -> [ terminalArg3 \in { TRUE, FALSE } |-> FALSE ]))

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
Prop == Head(<<<<TRUE, FALSE>>>>[1])

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
