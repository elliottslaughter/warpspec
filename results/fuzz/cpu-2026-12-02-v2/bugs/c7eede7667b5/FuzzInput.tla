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
Act1 ==
  var0'
    \in { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }
      \intersect { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> }

(*
  @type: (() => Bool);
*)
Init ==
  var0 = Tail(<<<<"value1_OF_MODEL">>, <<"value2_OF_MODEL">>>>[1]) /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { (((\A q3 \in { {TRUE}, {FALSE} }: FALSE) <=> FALSE)
          <=> FALSE),
        FALSE }:
        step < 5
          /\ var0' = <<"value1_OF_MODEL", "value2_OF_MODEL">>
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
Prop == <>(<>([](<>([]FALSE))) ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
