------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Bool);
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
Act1 == var0' = <<TRUE, FALSE>>

(*
  @type: (() => Bool);
*)
Init == var0 = Append(<<TRUE, FALSE>>, FALSE) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' = [ terminalArg2 \in { TRUE, FALSE } |-> var0 ][FALSE]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == Head(var0) => FALSE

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
Prop == \A q3 \in Head(<<{1}, {2}, {3}>>): FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
