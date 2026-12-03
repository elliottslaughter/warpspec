------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Set(Bool));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Seq(MODEL));
*)
Op1 == <<"value1_OF_MODEL", "value2_OF_MODEL">>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = DOMAIN ([ terminalArg2 \in { {TRUE}, {FALSE} } |-> FALSE ])
        \ { {TRUE}, {FALSE} }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam3 \in { (LET (*
          @type: (() => <<Str>>);
        *)
        LocalOp4 == <<"">>
        IN
        "default_OF_MODEL"),
        "default_OF_MODEL" }:
        step < 5 /\ var0' = { {TRUE}, {FALSE} } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == [field0 |-> FALSE, field1 |-> <<{"1"}, {"2"}, {"3"}>>]["field0"]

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
