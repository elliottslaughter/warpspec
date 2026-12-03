------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool, Bool) => Bool);
*)
Op3(parameter1, parameter2) == parameter1

(*
  @type: ((Str) => Bool);
*)
Act5(actionArg4) == var0' = "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Init == var0 = <<"default_OF_MODEL">>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in { (CASE FALSE -> "default_OF_MODEL"),
            var0,
            "default_OF_MODEL",
            var0,
            "default_OF_MODEL" }
            \intersect { "value1_OF_MODEL", "value2_OF_MODEL" }
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  [field0 |-> { "value1_OF_MODEL", "value2_OF_MODEL" }, field1 |-> ""]
    \in { [field0 |-> {"value1_OF_MODEL"}, field1 |-> "1"],
      [field0 |-> {"value2_OF_MODEL"}, field1 |-> "2"],
      [field0 |-> {"value3_OF_MODEL"}, field1 |-> "3"] }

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
  \A q6 \in { (CASE \A q7 \in { TRUE, FALSE }: FALSE -> FALSE), FALSE, FALSE }:
    q6

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
