------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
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
Init == var0 = 1 \div 1 /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in { [field0 |->
            [ indexedArg2 \in {[field1 |-> TRUE]} |-> TRUE ]],
        [field0 |-> [ indexedArg3 \in {[field1 |-> FALSE]} |-> FALSE ]] }:
        step < 5 /\ var0' = 1 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE \notin { TRUE, FALSE }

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
Prop == <>(FALSE ~> FALSE) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
