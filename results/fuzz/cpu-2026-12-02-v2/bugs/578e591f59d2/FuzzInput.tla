------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(MODEL);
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
Init ==
  var0
      \in {(LET (*
        @type: ((Bool, (((Bool -> Bool)) => Bool)) => Seq(MODEL));
      *)
      LocalOp3(parameter1, parameter2(_)) ==
        <<"value1_OF_MODEL", "value2_OF_MODEL">>
      IN
      <<"value1_OF_MODEL", "value2_OF_MODEL">>)}
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>
        /\ step' = step + 1
        /\ TRUE))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == IF FALSE THEN TRUE ELSE ~([field0 |-> FALSE]["field0"] <=> FALSE)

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
