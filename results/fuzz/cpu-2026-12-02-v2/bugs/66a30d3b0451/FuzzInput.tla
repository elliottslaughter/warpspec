------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Set(Bool));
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
  var0 \in DOMAIN ([ terminalArg3 \in { {{TRUE}}, {{FALSE}} } |-> FALSE ])
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in {{
            filtered4 \in { { TRUE, FALSE }, { TRUE, FALSE }, { TRUE, FALSE } }:
              FALSE
          }}
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == LET (*@type: ((Int) => Bool); *) LocalOp2(parameter1) == FALSE IN FALSE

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
Prop ==
  [field0 |-> FALSE, field1 |-> step, field2 |-> "", field3 |-> FALSE]["field0"]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
