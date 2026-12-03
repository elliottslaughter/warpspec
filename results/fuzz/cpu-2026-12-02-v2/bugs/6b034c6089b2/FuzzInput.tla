------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Str);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => { field0: (Bool -> Bool) });
*)
Op1 == [field0 |-> [ terminalArg2 \in { TRUE, FALSE } |-> FALSE ]]

(*
  @type: (() => Bool);
*)
Init == var0 \in { { "1", "2", "3" }, { "1", "2", "3" } } /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { (<<{ "value1_OF_MODEL", "value2_OF_MODEL" }, FALSE>>[
          1
        ]
          \intersect { "value1_OF_MODEL", "value2_OF_MODEL" }),
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" },
        { "value1_OF_MODEL", "value2_OF_MODEL" } }:
        step < 5 /\ var0' = { "1", "2", "3" } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  IF { [field1 |-> TRUE], [field1 |-> FALSE] }
    \subseteq { [field1 |-> TRUE], [field1 |-> FALSE] }
  THEN FALSE
  ELSE FALSE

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
Prop == step <= (LET (*@type: (() => Int); *) LocalOp4 == step IN 1) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
