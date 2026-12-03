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
Op1 == FALSE

(*
  @type: ((MODEL) => Bool);
*)
Act3(actionArg2) == var0' = 1

(*
  @type: (() => Bool);
*)
Init == var0 = Len(<<TRUE, FALSE>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in { <<"1", <<"value1_OF_MODEL">>, TRUE>>,
        <<"2", <<"value2_OF_MODEL">>, FALSE>>,
        <<"3", <<"value3_OF_MODEL">>, TRUE>> }:
        step < 5 /\ var0' = 1 /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<FALSE>>[1]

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
Prop == <>([]([](FALSE ~> FALSE)))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
