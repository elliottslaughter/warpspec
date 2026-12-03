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
Init == var0 \in { (1): mapped1 \in { TRUE, FALSE } } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5 /\ var0' \in UNION ({ {1}, {2}, {3} }) /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == CASE <<TRUE, FALSE>>[var0] -> FALSE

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
Prop == { [field0 |-> ""]["field0"], "", "", "" } \subseteq { "1", "2", "3" }

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
