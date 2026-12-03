------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Bool);
  *)
  var0

VARIABLE
  (*
    @type: Bool;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Act3 == var0' = UNION ({ var0, { TRUE, FALSE }, var0 })

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { [field0 |-> { TRUE, FALSE }]["field0"],
        { TRUE, FALSE },
        { TRUE, FALSE } }
    /\ var1 = FALSE
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (var1 <=> [field1 |-> 1]["field1"] \notin { 1, 2, 3 })
        /\ var0' = { TRUE, FALSE }
        /\ UNCHANGED var1
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  ENABLED (IF var1
  THEN var1
  ELSE [ terminalArg2 \in { TRUE, FALSE } |-> var1 ][FALSE])

(*
  @type: (() => Bool);
*)
Fairness == SF_FALSE(var1)

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  <<"1", "2", "3">> \in [field2 |-> { <<"1">>, <<"2">>, <<"3">> }]["field2"]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
