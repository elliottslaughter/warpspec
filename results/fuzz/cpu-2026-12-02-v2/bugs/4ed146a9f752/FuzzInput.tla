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
Op1 == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in { <<TRUE, FALSE>>, <<TRUE, FALSE>>, <<TRUE, FALSE>> } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { [field0 |->
            [field1 |-> [ indexedArg3 \in {TRUE} |-> "value1_OF_MODEL" ]]],
        [field0 |->
            [field1 |-> [ indexedArg4 \in {FALSE} |-> "value2_OF_MODEL" ]]] }:
        step < 5 /\ var0' = <<TRUE, FALSE>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == IF FALSE /= FALSE THEN FALSE ELSE FALSE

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
