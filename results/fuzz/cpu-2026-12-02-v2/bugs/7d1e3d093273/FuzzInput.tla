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
  @type: (() => Bool);
*)
Init ==
  var0
      \in { <<"default_OF_MODEL">>[1],
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL",
        "default_OF_MODEL" }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in {"model4_OF_MODEL"}:
        step < 5
          /\ var0'
            \in { actionParam3,
              var0,
              "default_OF_MODEL",
              actionParam3,
              var0,
              "default_OF_MODEL" }
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  ~(CHOOSE bound1 \in (LET (*
    @type: (() => Set(Bool));
  *)
  LocalOp2 == { TRUE, FALSE }
  IN
  { TRUE, FALSE })
    \intersect { TRUE, FALSE }:
    bound1)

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
