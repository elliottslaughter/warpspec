------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Seq(Bool));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (((Seq(Bool) -> Bool)) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Init == var0 = <<{ <<TRUE>>, <<FALSE>> }>>[1] /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in [
            terminalArg4 \in { TRUE, FALSE } |->
              <<{ {<<TRUE>>}, {<<FALSE>>} }>>
          ][
            FALSE
          ][
            1
          ]
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*@type: (() => Set(Set(Bool))); *) LocalOp3 == { {TRUE}, {FALSE} } IN
  FALSE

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
