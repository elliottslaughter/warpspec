------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Bool);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Int) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act3 == var0' = { TRUE, FALSE }

(*
  @type: (() => Bool);
*)
Init == var0 \in Head(<<{{TRUE}}, {{FALSE}}>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in [field2 |-> { 1, 2, 3 },
        field3 |-> [field0 |-> [field1 |-> FALSE]]][
        "field2"
      ]:
        step < 5 /\ var0' = { TRUE, FALSE } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<FALSE, FALSE>>[1]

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
Prop == CASE Head(<<<<TRUE>>, <<FALSE>>>>[step]) -> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
