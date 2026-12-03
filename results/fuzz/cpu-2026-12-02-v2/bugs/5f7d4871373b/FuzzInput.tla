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
      = Tail((Append(<<"value1_OF_MODEL", "value2_OF_MODEL">>, "default_OF_MODEL")))
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam1 \in {(CASE (LET (*
          @type: (() => <<Bool>>);
        *)
        LocalOp2 == <<FALSE>>
        IN
        <<FALSE>>)[
          1
        ]
          -> "")}:
        step < 5
          /\ var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == <<FALSE, <<TRUE, FALSE>>>>[1]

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
