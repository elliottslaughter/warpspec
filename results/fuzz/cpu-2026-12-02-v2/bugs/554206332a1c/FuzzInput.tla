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
  @type: ((((Str) => Bool)) => Bool);
*)
Act2(actionArg1(_)) == var0' = [field0 |-> FALSE]

(*
  @type: (() => Bool);
*)
Init == var0 = [ [field0 |-> FALSE] EXCEPT !["field0"] = FALSE ] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { {<<<<"value1_OF_MODEL">>, <<"1">>>>},
        {<<<<"value2_OF_MODEL">>, <<"2">>>>},
        {<<<<"value3_OF_MODEL">>, <<"3">>>>} }:
        step < 5 /\ var0' = [field0 |-> FALSE] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [field2 |-> [field1 |-> FALSE]]["field2"]["field1"]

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
