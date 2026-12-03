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
  @type: (() => Bool);
*)
Act2 == var0' = <<FALSE>>

(*
  @type: (() => Bool);
*)
Init == var0 \in Head(<<{<<TRUE>>}, {<<FALSE>>}>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next == ((step < 5 /\ Act2 /\ step' = step + 1)) \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (LET (*@type: (() => Int); *) LocalOp1 == step IN 1) > step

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
