------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((Set(Bool)) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 \in { (mapped3): mapped3 \in { TRUE, FALSE } } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' \in (CASE <<FALSE>>[1] -> { TRUE, FALSE })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<"1", "2", "3">>[step] = ""

(*
  @type: (() => Bool);
*)
Fairness == WF_var0(FALSE)

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  (LET (*@type: ((Set(Bool)) => Bool); *) Lambda5(parameter4) == var0 IN
  Op2(Lambda5))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
