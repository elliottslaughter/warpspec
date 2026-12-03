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
  @type: (() => Str);
*)
Op1 == ""

(*
  @type: (() => Bool);
*)
Init == var0 = (IF FALSE THEN <<TRUE, FALSE>> ELSE <<TRUE, FALSE>>) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { ({ [field0 |-> "value1_OF_MODEL"],
          [field0 |-> "value2_OF_MODEL"] }
          \ { [field0 |-> "value1_OF_MODEL"], [field0 |-> "value2_OF_MODEL"] }),
        { [field0 |-> "value1_OF_MODEL"], [field0 |-> "value2_OF_MODEL"] } }:
        step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == var0[step] <=> FALSE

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
Prop == [field1 |-> <<FALSE>>]["field1"][1]

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
