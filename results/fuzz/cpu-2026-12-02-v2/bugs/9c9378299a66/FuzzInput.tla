------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: (Bool -> Bool) };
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
      = [field2 |-> [field0 |-> [ terminalArg1 \in { TRUE, FALSE } |-> FALSE ]]][
        "field2"
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' = [field0 |-> [ terminalArg2 \in { TRUE, FALSE } |-> FALSE ]]
        /\ step' = step + 1
        /\ 1 <= 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [ [field1 |-> FALSE] EXCEPT !["field1"] = FALSE ]["field1"]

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
