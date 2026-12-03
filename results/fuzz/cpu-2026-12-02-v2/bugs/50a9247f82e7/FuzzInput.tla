------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: MODEL };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => <<Bool>>);
*)
Op1 == <<FALSE>>

(*
  @type: ((<<Seq((Bool -> Bool))>>) => Bool);
*)
Act3(actionArg2) == var0' = [field0 |-> "default_OF_MODEL"]

(*
  @type: (() => Bool);
*)
Init == var0 \in {[field0 |-> "default_OF_MODEL"]} /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {(CASE FALSE <=> FALSE -> "default_OF_MODEL")}
        \union { "value1_OF_MODEL", "value2_OF_MODEL" }:
        step < 5 /\ var0' = [field0 |-> actionParam4] /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == 0 < step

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
Prop == []((FALSE \notin { TRUE, FALSE } ~> FALSE) ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
