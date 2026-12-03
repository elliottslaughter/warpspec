------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
  *)
  var0

VARIABLE
  (*
    @type: Bool;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Init == var0 = (SubSeq(<<"1", "2", "3">>, 1, 1))[1] /\ var1 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5/\ var1/\ var1' = FALSE/\ UNCHANGED var0/\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*@type: (() => <<MODEL>>); *) LocalOp2 == <<"default_OF_MODEL">> IN
  <<"default_OF_MODEL">>)[
    1
  ]
    /= "default_OF_MODEL"

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
