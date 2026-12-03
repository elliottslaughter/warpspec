------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: Bool };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((<<<<Bool>>>>) => Bool)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = [field0 |-> FALSE] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ (var0' \in {var0} \/ var0' = [field0 |-> FALSE])
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == (Head(<<<<TRUE>>, <<FALSE>>>>) \o <<TRUE, FALSE>>)[step]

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
  LET (*
    @type: (() => MODEL);
  *)
  LocalOp3 ==
    (IF FALSE
    THEN <<"value1_OF_MODEL", "value2_OF_MODEL">>
    ELSE <<"value1_OF_MODEL", "value2_OF_MODEL">>)[
      1
    ]
  IN
  FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
