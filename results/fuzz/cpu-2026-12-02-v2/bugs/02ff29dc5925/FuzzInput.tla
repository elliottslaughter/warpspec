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
  @type: (() => Set(Bool));
*)
Op1 == { TRUE, FALSE }

(*
  @type: (() => Bool);
*)
Act2 == var0' = { TRUE, FALSE }

(*
  @type: (() => Bool);
*)
Init == var0 \in Head(<<{{TRUE}}, {{FALSE}}>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ ((var0' = { TRUE, FALSE } \/ var0' = { TRUE, FALSE })
          \/ var0' = { TRUE, FALSE })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == DOMAIN ([field0 |-> FALSE]) \subseteq { "1", "2", "3" }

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
