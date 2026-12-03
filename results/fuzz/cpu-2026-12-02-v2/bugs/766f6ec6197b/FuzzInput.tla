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
  @type: ((Bool) => Bool);
*)
Op2(parameter1) == parameter1

(*
  @type: (() => Bool);
*)
Act4 == var0' = <<FALSE>>

(*
  @type: (() => Bool);
*)
Init == var0 \in Head(<<{<<TRUE>>}, {<<FALSE>>}>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { {[field0 |-> <<"value1_OF_MODEL">>, field1 |-> TRUE]},
        {[field0 |-> <<"value2_OF_MODEL">>, field1 |-> FALSE]} }:
        step < 5 /\ var0' = <<FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == \A q3 \in { {"1"}, {"2"}, {"3"} }: FALSE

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
